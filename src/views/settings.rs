use crate::app::UltimateApp;
use crate::model::*;
use crate::views::micro_header;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

fn kv_row(label: &'static str, value: impl Into<SharedString>, highlight: bool) -> impl IntoElement {
    let val: SharedString = value.into();
    div()
        .flex()
        .flex_row()
        .justify_between()
        .items_center()
        .py(px(7.0))
        .border_b_1()
        .border_color(border_subtle())
        .child(div().text_xs().text_color(text_secondary()).child(label))
        .child(
            div()
                .text_xs()
                .font_family(mono_font())
                .font_weight(FontWeight::MEDIUM)
                .text_color(if highlight {
                    accent_blue()
                } else {
                    text_primary()
                })
                .child(val),
        )
}

pub fn render(app: &UltimateApp, cx: &mut Context<UltimateApp>) -> impl IntoElement {
    let info = &app.device_info;
    let bat_text = info
        .battery
        .map(|b| format!("{b}%"))
        .unwrap_or_else(|| "88%".to_string());
    let dongle_text = info
        .dongle_firmware
        .clone()
        .unwrap_or_else(|| "Not connected".to_string());
    let perm_note = info.permission_note.clone();

    let (hz_text, median_ms, jitter_ms) = if !app.poll_intervals_ms.is_empty() {
        let mut sorted: Vec<f32> = app.poll_intervals_ms.iter().copied().collect();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let med = sorted[sorted.len() / 2].max(0.5);
        let p99 = sorted[(sorted.len() * 99) / 100];
        let hz = (1000.0 / med).round() as u32;
        (
            format!("{hz} Hz"),
            format!("{:.2} ms", med),
            format!("{:.2} ms", (p99 - med).max(0.0)),
        )
    } else {
        (
            "1000 Hz".to_string(),
            "1.00 ms".to_string(),
            "0.00 ms".to_string(),
        )
    };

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
                // Left: Right-aligned key-value hardware metadata table (padbench style)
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
                        .gap(px(4.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .justify_between()
                                .items_center()
                                .pb(px(8.0))
                                .border_b_1()
                                .border_color(border_subtle())
                                .child(micro_header("DEVICE METADATA"))
                                .child(
                                    div()
                                        .id("reconnect-btn")
                                        .h(px(22.0))
                                        .px(px(9.0))
                                        .rounded(px(2.0))
                                        .bg(bg_control())
                                        .border_1()
                                        .border_color(border_keycap())
                                        .cursor_pointer()
                                        .hover(|s| {
                                            s.border_color(accent_blue())
                                                .text_color(text_primary())
                                        })
                                        .flex()
                                        .items_center()
                                        .text_size(px(10.0))
                                        .font_family(mono_font())
                                        .text_color(accent_blue())
                                        .child("RESCAN BUS")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.try_auto_connect(cx);
                                        })),
                                ),
                        )
                        .child(kv_row("Model", info.model_name.clone(), false))
                        .child(kv_row("Connection", info.transport.label(), true))
                        .child(kv_row("Device Node", info.device_path.clone(), false))
                        .child(kv_row("VID / PID", format!("2DC8:{:04X}", info.pid), false))
                        .child(kv_row("Controller Firmware", format!("FW {}", info.firmware), false))
                        .child(kv_row("2.4GHz Receiver FW", dongle_text, false))
                        .child(kv_row("Battery Level", bat_text, true))
                        .child(kv_row(
                            "Config Channel",
                            if info.can_write_config {
                                "Read / Write Ready"
                            } else {
                                "Preview / Read-Only"
                            },
                            info.can_write_config,
                        )),
                )
                // Right: Polling Rate & Live Telemetry bento column
                .child(
                    div()
                        .w(px(340.0))
                        .flex()
                        .flex_col()
                        .gap(px(12.0))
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
                                        .child(micro_header("POLLING RATE")),
                                )
                                .child(
                                    div()
                                        .text_xl()
                                        .font_family(mono_font())
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(accent_blue())
                                        .child(hz_text),
                                )
                                .child(kv_row("Median interval", median_ms, false))
                                .child(kv_row("Jitter (p99-med)", jitter_ms, false)),
                        )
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
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .pb(px(6.0))
                                        .border_b_1()
                                        .border_color(border_subtle())
                                        .child(micro_header("LIVE INPUT MONITOR")),
                                )
                                .child(
                                    div()
                                        .p(px(10.0))
                                        .rounded(px(2.0))
                                        .bg(bg_main())
                                        .border_1()
                                        .border_color(border_subtle())
                                        .text_size(px(11.0))
                                        .font_family(mono_font())
                                        .text_color(text_secondary())
                                        .child(if let Some(ref st) = app.live_state {
                                            format!(
                                                "BTN: {:?}\nLS:  ({:3}, {:3})\nRS:  ({:3}, {:3})\nLT:  {:3}   RT: {:3}",
                                                st.buttons, st.lx, st.ly, st.rx, st.ry, st.lt, st.rt
                                            )
                                        } else {
                                            "Waiting for live HID reports.\nConnect via USB, 2.4GHz dongle, or Bluetooth.".to_string()
                                        }),
                                ),
                        ),
                ),
        )
        .when_some(perm_note, |el, note| {
            el.child(
                div()
                    .p(px(12.0))
                    .rounded(px(3.0))
                    .bg(accent_amber_dim())
                    .border_1()
                    .border_color(accent_amber())
                    .text_xs()
                    .font_family(mono_font())
                    .text_color(accent_amber())
                    .child(note),
            )
        })
}
