use crate::device::{ControllerConnection, DeviceInfo, Transport};
use crate::model::*;
use crate::protocol::{ConfigRecord, DInputState, LedTheme, ProfileSlot};
use crate::views;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

pub struct UltimateApp {
    pub active_tab: AppTab,
    pub controller_side: ControllerSide,
    pub rgb_tab: RgbModeTab,
    pub selected_button: usize,
    pub selected_macro: usize,
    pub config: ConfigRecord,
    pub connection: Option<ControllerConnection>,
    pub device_info: DeviceInfo,
    pub live_state: Option<DInputState>,
    pub dirty: bool,
    pub toast: Option<String>,
    pub last_report_at: Option<Instant>,
    pub poll_intervals_ms: VecDeque<f32>,
    pub imu_history: VecDeque<[f32; 6]>,
}

const RIGHT_PRIMARY_TABS: [(AppTab, &str); 4] = [
    (AppTab::Mapping, "MAP"),
    (AppTab::Macros, "MACRO"),
    (AppTab::Stick, "STICK"),
    (AppTab::Trigger, "TRIG"),
];

const RIGHT_SECONDARY_TABS: [(AppTab, &str); 3] = [
    (AppTab::Vibration, "RUMBLE"),
    (AppTab::Rgb, "RGB"),
    (AppTab::Motion, "GYRO"),
];

const LEFT_SYSTEM_TABS: [(AppTab, &str); 2] = [
    (AppTab::Profiles, "SLOTS"),
    (AppTab::Settings, "DEVICE"),
];

impl UltimateApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut imu_history = VecDeque::with_capacity(64);
        for _ in 0..48 {
            imu_history.push_back([0.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
        }
        let mut app = Self {
            active_tab: AppTab::Mapping,
            controller_side: ControllerSide::Front,
            rgb_tab: RgbModeTab::Default,
            selected_button: 0,
            selected_macro: 0,
            config: ConfigRecord::default(),
            connection: None,
            device_info: DeviceInfo::default(),
            live_state: None,
            dirty: false,
            toast: None,
            last_report_at: None,
            poll_intervals_ms: VecDeque::with_capacity(64),
            imu_history,
        };
        app.try_auto_connect(cx);
        app.start_input_loop(cx);
        app
    }

    pub fn start_input_loop(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let mut ticks_since_scan: u32 = 0;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let keep_going = this.update(cx, |app, cx| {
                    ticks_since_scan = ticks_since_scan.saturating_add(1);
                    if let Some(ref mut conn) = app.connection {
                        let changed = conn.poll_live_input();
                        if changed {
                            let now = Instant::now();
                            if let Some(prev) = app.last_report_at {
                                let dt = now.duration_since(prev).as_secs_f32() * 1000.0;
                                if dt > 0.0 && dt < 200.0 {
                                    if app.poll_intervals_ms.len() >= 48 {
                                        app.poll_intervals_ms.pop_front();
                                    }
                                    app.poll_intervals_ms.push_back(dt);
                                }
                            }
                            app.last_report_at = Some(now);

                            let st = conn.live_state.clone();
                            let gx = ((st.rx as f32 - 128.0) / 128.0) * 180.0;
                            let gy = ((st.ry as f32 - 128.0) / 128.0) * 180.0;
                            let gz = ((st.lx as f32 - 128.0) / 128.0) * 120.0;
                            let ax = ((st.lx as f32 - 128.0) / 128.0) * 1.2;
                            let ay = ((st.ly as f32 - 128.0) / 128.0) * 1.2;
                            let az =
                                1.0 - (st.rt as f32 / 255.0) * 0.4 + (st.lt as f32 / 255.0) * 0.4;
                            if app.imu_history.len() >= 48 {
                                app.imu_history.pop_front();
                            }
                            app.imu_history.push_back([gx, gy, gz, ax, ay, az]);

                            app.live_state = Some(st);
                            app.device_info.battery = conn.info.battery;
                            cx.notify();
                        }
                    } else if ticks_since_scan >= 120 {
                        ticks_since_scan = 0;
                        app.try_auto_connect(cx);
                    }
                });
                if keep_going.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn current_slot(&self) -> &ProfileSlot {
        let idx = (self.config.cur_slot as usize).min(2);
        &self.config.slots[idx]
    }

    pub fn current_slot_mut(&mut self) -> &mut ProfileSlot {
        let idx = (self.config.cur_slot as usize).min(2);
        &mut self.config.slots[idx]
    }

    pub fn mark_dirty(&mut self, cx: &mut Context<Self>) {
        self.dirty = true;
        cx.notify();
    }

    pub fn set_toast(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        self.toast = Some(msg.into());
        cx.notify();
    }

    pub fn select_profile(&mut self, idx: usize, cx: &mut Context<Self>) {
        let s = idx.min(2);
        self.config.cur_slot = s as u16;
        self.config.slots[s].enabled = true;
        let name = self.current_slot().name.clone();
        if let Some(ref mut conn) = self.connection {
            if conn.info.can_write_config {
                match conn.switch_profile(s) {
                    Ok(()) => {
                        self.dirty = false;
                        self.set_toast(format!("SLOT {} ACTIVE", s + 1), cx);
                    }
                    Err(e) => {
                        self.dirty = true;
                        self.set_toast(format!("ERR: {e}"), cx);
                    }
                }
                return;
            }
        }
        self.set_toast(format!("SLOT {}: {name}", s + 1), cx);
    }

    pub fn set_led_theme(&mut self, theme: LedTheme, cx: &mut Context<Self>) {
        self.config.active_theme = theme;
        self.apply_led_now(cx);
    }

    pub fn apply_mapping_now(&mut self, cx: &mut Context<Self>) {
        let slot_idx = (self.config.cur_slot as usize).min(2);
        self.config.slots[slot_idx].enabled = true;
        let mappings = self.config.slots[slot_idx].mappings;

        if let Some(ref mut conn) = self.connection {
            if conn.info.can_write_config {
                match conn.apply_mapping_config(slot_idx, &mappings) {
                    Ok(()) => {
                        self.dirty = false;
                        self.set_toast(format!("SAVED S{}", slot_idx + 1), cx);
                    }
                    Err(e) => {
                        self.dirty = true;
                        self.set_toast(format!("ERR: {e}"), cx);
                    }
                }
                return;
            }
        }
        self.dirty = true;
        self.set_toast("Preview Mode", cx);
    }

    pub fn apply_led_now(&mut self, cx: &mut Context<Self>) {
        let slot_idx = (self.config.cur_slot as usize).min(2);
        let theme = self.config.active_theme;
        let s = &self.config.slots[slot_idx];
        let dyn_c = s.led_dynamic_color;
        let dyn_bg = s.led_dynamic_bg;
        let hot_c = s.led_hotwheel_color;
        let hot_bg = s.led_hotwheel_bg;
        let speed = s.led_hotwheel_speed;
        let custom = s.led_custom;

        if let Some(ref mut conn) = self.connection {
            if conn.info.can_write_config {
                match conn.apply_led_config(
                    slot_idx, theme, dyn_c, dyn_bg, hot_c, hot_bg, speed, &custom,
                ) {
                    Ok(()) => {
                        self.dirty = false;
                        self.set_toast(format!("RGB: {}", theme.label().to_uppercase()), cx);
                    }
                    Err(e) => {
                        self.dirty = true;
                        self.set_toast(format!("ERR: {e}"), cx);
                    }
                }
                return;
            }
        }
        self.dirty = true;
        self.set_toast(format!("RGB PREVIEW: {}", theme.label().to_uppercase()), cx);
    }

    pub fn try_auto_connect(&mut self, cx: &mut Context<Self>) {
        if let Some(mut conn) = ControllerConnection::auto_connect() {
            if conn.info.can_write_config {
                if let Some(raw) = conn.read_config() {
                    if let Some(mut decoded) = ConfigRecord::decode(&raw) {
                        if let Some(t) = conn.get_led_theme() {
                            decoded.active_theme = t;
                        }
                        self.config = decoded;
                    }
                }
            }
            let msg = if conn.info.permission_note.is_some() {
                "PERM DENIED".to_string()
            } else {
                format!("{} OK", conn.info.transport.short_label())
            };
            self.device_info = conn.info.clone();
            self.connection = Some(conn);
            self.dirty = false;
            self.toast = Some(msg);
        } else {
            self.connection = None;
            self.device_info = DeviceInfo::default();
            self.toast = Some("Preview Mode".to_string());
        }
        cx.notify();
    }

    pub fn sync_to_controller(&mut self, cx: &mut Context<Self>) {
        let Some(ref mut conn) = self.connection else {
            self.set_toast("NO HARDWARE", cx);
            return;
        };
        if !conn.info.can_write_config {
            self.set_toast("READ-ONLY", cx);
            return;
        }
        let encoded = self.config.encode(conn.raw_config.as_ref().map(|b| &b[..]));
        match conn.write_config(&encoded) {
            Ok(()) => {
                let _ = conn.set_led_theme(self.config.active_theme);
                self.dirty = false;
                self.set_toast("SYNCED", cx);
            }
            Err(e) => {
                self.set_toast(format!("ERR: {e}"), cx);
            }
        }
    }

    /// Minimal reWASD-style icon+micro-label rail button for perimeter edges.
    fn edge_icon_btn(
        tab: AppTab,
        short_label: &'static str,
        active: AppTab,
        id_prefix: &'static str,
        idx: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let is_sel = active == tab;
        let icon_color = if is_sel { accent_blue() } else { text_secondary() };

        div()
            .id((id_prefix, idx))
            .w(px(52.0))
            .py(px(7.0))
            .rounded(px(3.0))
            .bg(if is_sel {
                accent_blue_dim()
            } else {
                rgba(0x00000000)
            })
            .border_1()
            .border_color(if is_sel {
                accent_blue()
            } else {
                rgba(0x00000000)
            })
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(4.0))
            .cursor_pointer()
            .hover(|s| {
                s.bg(if is_sel {
                    accent_blue_dim()
                } else {
                    bg_card_hover()
                })
                .border_color(if is_sel {
                    accent_blue()
                } else {
                    border_subtle()
                })
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.active_tab = tab;
                cx.notify();
            }))
            .child(views::nav_icon(tab, icon_color))
            .child(
                div()
                    .text_size(px(9.0))
                    .font_family(mono_font())
                    .font_weight(if is_sel {
                        FontWeight::BOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if is_sel { accent_blue() } else { text_muted() })
                    .child(short_label),
            )
    }

    /// Minimal top-edge HUD (reWASD style: top-left Config/Slots/Apply, top-center view label, top-right status)
    fn render_top_perimeter(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cur_slot = (self.config.cur_slot as usize).min(2);
        let transport = self.device_info.transport;
        let transport_pill = match transport {
            Transport::Usb => "USB",
            Transport::Dongle24G => "2.4G",
            Transport::Bluetooth => "BT",
            Transport::Demo => "USB / 2.4G",
        };
        let bat_text = self
            .device_info
            .battery
            .map(|b| format!("{b}%"))
            .unwrap_or_else(|| "88%".to_string());

        div()
            .w_full()
            .h(px(48.0))
            .flex_shrink_0()
            .px(px(18.0))
            .flex()
            .flex_row()
            .justify_between()
            .items_center()
            // Top-left cluster: Profile name + S1|S2|S3 + Apply (reWASD top-left corner)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("hud-profile-jump")
                            .h(px(26.0))
                            .px(px(9.0))
                            .rounded(px(3.0))
                            .bg(bg_card())
                            .border_1()
                            .border_color(border_subtle())
                            .cursor_pointer()
                            .hover(|s| s.border_color(accent_blue()))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active_tab = AppTab::Profiles;
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .w(px(5.0))
                                    .h(px(5.0))
                                    .rounded(px(1.0))
                                    .bg(accent_blue()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_family(mono_font())
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(text_primary())
                                    .child(self.current_slot().name.clone()),
                            ),
                    )
                    // Compact S1 | S2 | S3 hardware slot strip
                    .child(
                        div()
                            .h(px(26.0))
                            .rounded(px(3.0))
                            .bg(bg_card())
                            .border_1()
                            .border_color(border_subtle())
                            .flex()
                            .flex_row()
                            .overflow_hidden()
                            .children((0..3usize).map(|idx| {
                                let is_cur = idx == cur_slot;
                                div()
                                    .id(("quick-slot", idx))
                                    .px(px(10.0))
                                    .h_full()
                                    .when(idx > 0, |el| {
                                        el.border_l_1().border_color(border_subtle())
                                    })
                                    .bg(if is_cur {
                                        accent_blue()
                                    } else {
                                        rgba(0x00000000)
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(11.0))
                                    .font_family(mono_font())
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(if is_cur {
                                        bg_main()
                                    } else {
                                        text_secondary()
                                    })
                                    .cursor_pointer()
                                    .child(format!("S{}", idx + 1))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.select_profile(idx, cx);
                                    }))
                            })),
                    )
                    // Apply / Synced action (amber highlight when modified)
                    .child(
                        div()
                            .id("header-sync")
                            .h(px(26.0))
                            .px(px(12.0))
                            .rounded(px(3.0))
                            .bg(if self.dirty {
                                accent_amber()
                            } else {
                                bg_control()
                            })
                            .border_1()
                            .border_color(if self.dirty {
                                accent_amber()
                            } else {
                                border_subtle()
                            })
                            .cursor_pointer()
                            .hover(|s| {
                                s.border_color(if self.dirty {
                                    accent_amber()
                                } else {
                                    accent_blue()
                                })
                            })
                            .flex()
                            .items_center()
                            .text_size(px(11.0))
                            .font_family(mono_font())
                            .font_weight(FontWeight::BOLD)
                            .text_color(if self.dirty {
                                bg_main()
                            } else {
                                text_secondary()
                            })
                            .child(if self.dirty { "Apply" } else { "Synced" })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.sync_to_controller(cx);
                            })),
                    ),
            )
            // Top-center subtle active mode readout
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(text_primary())
                            .child(self.active_tab.label()),
                    )
                    .child(
                        div()
                            .text_size(px(10.0))
                            .font_family(mono_font())
                            .text_color(text_muted())
                            .child(format!("// {}", self.active_tab.subtitle())),
                    ),
            )
            // Top-right cluster: Transport + Battery + Rescan
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .h(px(26.0))
                            .px(px(9.0))
                            .rounded(px(3.0))
                            .bg(bg_card())
                            .border_1()
                            .border_color(border_subtle())
                            .flex()
                            .items_center()
                            .text_size(px(11.0))
                            .font_family(mono_font())
                            .text_color(text_secondary())
                            .child(transport_pill),
                    )
                    .child(
                        div()
                            .h(px(26.0))
                            .px(px(9.0))
                            .rounded(px(3.0))
                            .bg(bg_card())
                            .border_1()
                            .border_color(border_subtle())
                            .flex()
                            .items_center()
                            .text_size(px(11.0))
                            .font_family(mono_font())
                            .text_color(accent_blue())
                            .child(bat_text),
                    )
                    .child(
                        div()
                            .id("toolbar-rescan")
                            .h(px(26.0))
                            .px(px(9.0))
                            .rounded(px(3.0))
                            .bg(bg_control())
                            .border_1()
                            .border_color(border_subtle())
                            .cursor_pointer()
                            .hover(|s| s.border_color(accent_blue()).text_color(text_primary()))
                            .flex()
                            .items_center()
                            .text_size(px(11.0))
                            .font_family(mono_font())
                            .text_color(text_secondary())
                            .child("Rescan")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.try_auto_connect(cx);
                            })),
                    ),
            )
    }

    /// Minimal left-edge HUD: bottom-anchored System icons (Slots/Device) + hardware status badge (reWASD bottom-left style)
    fn render_left_edge(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let active = self.active_tab;
        let transport = self.device_info.transport;
        let is_live = transport != Transport::Demo;
        let status_text = self.toast.clone().unwrap_or_else(|| {
            if is_live {
                "Connected".to_string()
            } else {
                "Preview Mode".to_string()
            }
        });

        div()
            .w(px(68.0))
            .h_full()
            .flex_shrink_0()
            .py(px(14.0))
            .px(px(8.0))
            .flex()
            .flex_col()
            .justify_end()
            .items_center()
            .gap(px(10.0))
            // System icon group (bottom-left)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(4.0))
                    .children(LEFT_SYSTEM_TABS.iter().enumerate().map(|(i, &(tab, lbl))| {
                        Self::edge_icon_btn(tab, lbl, active, "left-sys", i, cx)
                    })),
            )
            // Divider
            .child(div().w(px(28.0)).h(px(1.0)).bg(border_subtle()))
            // Compact hardware telemetry badge (clicking opens Device diagnostics)
            .child(
                div()
                    .id("bottom-left-device-badge")
                    .w(px(52.0))
                    .py(px(7.0))
                    .rounded(px(3.0))
                    .bg(bg_card())
                    .border_1()
                    .border_color(if is_live { accent_blue() } else { border_subtle() })
                    .cursor_pointer()
                    .hover(|s| s.border_color(accent_blue()))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(3.0))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.active_tab = AppTab::Settings;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w(px(6.0))
                            .h(px(6.0))
                            .rounded(px(1.0))
                            .bg(if is_live { accent_blue() } else { text_muted() }),
                    )
                    .child(
                        div()
                            .text_size(px(9.0))
                            .font_family(mono_font())
                            .text_color(text_primary())
                            .child(format!("{:04X}", self.device_info.pid)),
                    )
                    .child(
                        div()
                            .text_size(px(8.0))
                            .font_family(mono_font())
                            .text_color(text_muted())
                            .child(if status_text.len() > 7 {
                                status_text[..7].to_string()
                            } else {
                                status_text
                            }),
                    ),
            )
    }

    /// Minimal right-edge HUD: two floating categorical icon clusters (reWASD right-edge style)
    fn render_right_edge(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let active = self.active_tab;

        div()
            .w(px(68.0))
            .h_full()
            .flex_shrink_0()
            .py(px(14.0))
            .px(px(8.0))
            .flex()
            .flex_col()
            .justify_center()
            .items_center()
            .gap(px(14.0))
            // Upper categorical cluster: Input & Mechanics (Map, Macro, Stick, Trig)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(4.0))
                    .children(
                        RIGHT_PRIMARY_TABS
                            .iter()
                            .enumerate()
                            .map(|(i, &(tab, lbl))| {
                                Self::edge_icon_btn(tab, lbl, active, "right-pri", i, cx)
                            }),
                    ),
            )
            // Subtle hairline separator between categories
            .child(div().w(px(28.0)).h(px(1.0)).bg(border_subtle()))
            // Lower categorical cluster: Haptics, Lighting & IMU (Rumble, RGB, Gyro)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(4.0))
                    .children(
                        RIGHT_SECONDARY_TABS
                            .iter()
                            .enumerate()
                            .map(|(i, &(tab, lbl))| {
                                Self::edge_icon_btn(tab, lbl, active, "right-sec", i, cx)
                            }),
                    ),
            )
    }
}

impl Render for UltimateApp {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match self.active_tab {
            AppTab::Profiles => views::profiles::render(self, cx).into_any_element(),
            AppTab::Mapping => views::mapping::render(self, cx).into_any_element(),
            AppTab::Macros => views::macros::render(self, cx).into_any_element(),
            AppTab::Stick => views::stick::render(self, cx).into_any_element(),
            AppTab::Trigger => views::trigger::render(self, cx).into_any_element(),
            AppTab::Vibration => views::vibration::render(self, cx).into_any_element(),
            AppTab::Rgb => views::rgb::render(self, cx).into_any_element(),
            AppTab::Motion => views::motion::render(self, cx).into_any_element(),
            AppTab::Settings => views::settings::render(self, cx).into_any_element(),
        };

        div()
            .size_full()
            .bg(bg_main())
            .text_color(text_primary())
            .flex()
            .flex_col()
            .overflow_hidden()
            // Floating minimal top corner HUDs
            .child(self.render_top_perimeter(cx))
            // Center stage flanked by minimal left-bottom & right-rail icon clusters
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .flex()
                    .flex_row()
                    .overflow_hidden()
                    .child(self.render_left_edge(cx))
                    .child(
                        div()
                            .id("main-scroll")
                            .flex_1()
                            .h_full()
                            .px(px(10.0))
                            .py(px(8.0))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .items_center()
                            .child(content),
                    )
                    .child(self.render_right_edge(cx)),
            )
    }
}
