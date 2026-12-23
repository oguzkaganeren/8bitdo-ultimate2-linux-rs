use crate::device::{
    discover_devices, ControllerConnection, DeviceInfo, DiscoveredDevice, Transport,
};
use crate::model::*;
use crate::presets::{
    build_preset, delete_library_profile, list_library_profiles, load_full_backup,
    load_slot_from_library, save_full_backup, save_slot_to_library, LibraryEntry,
};
use crate::protocol::{
    ConfigRecord, DInputState, LedTheme, MacroStep, ProfileSlot, COMBO_BITS,
};
use crate::views;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const MAX_UNDO_HISTORY: usize = 32;

fn send_desktop_notification(title: &str, body: &str) {
    let _ = Command::new("notify-send")
        .args(["-a", "8BitDo Ultimate 2", "-u", "normal", title, body])
        .spawn();
}

pub struct UltimateApp {
    pub focus_handle: FocusHandle,
    pub active_tab: AppTab,
    pub controller_side: ControllerSide,
    pub rgb_tab: RgbModeTab,
    pub selected_button: Option<usize>,
    pub combo_mode: bool,
    pub selected_macro: usize,
    pub selected_macro_step: Option<usize>,
    pub recording_macro: bool,
    pub last_record_at: Option<Instant>,
    pub prev_recorded_bits: u16,
    pub rgb_brush_color: u32,
    pub rgb_edit_bg: bool,
    pub rgb_mirror_mode: bool,
    pub imu_simulate: bool,
    pub imu_live_hardware: bool,
    pub low_battery_notified: bool,
    pub editing_profile_idx: Option<usize>,
    pub editing_macro_idx: Option<usize>,
    pub editing_name_buf: String,
    pub config: ConfigRecord,
    pub undo_stack: Vec<ConfigRecord>,
    pub redo_stack: Vec<ConfigRecord>,
    pub library_entries: Vec<LibraryEntry>,
    pub connection: Option<ControllerConnection>,
    pub discovered_devices: Vec<DiscoveredDevice>,
    pub device_info: DeviceInfo,
    pub live_state: Option<DInputState>,
    pub dirty: bool,
    pub toast: Option<String>,
    pub toast_expires_at: Option<Instant>,
    pub poll_intervals_ms: VecDeque<f32>,
    pub imu_history: VecDeque<[f32; 6]>,
    pub ls_trail: VecDeque<(f32, f32)>,
    pub rs_trail: VecDeque<(f32, f32)>,
    pub ls_outer_samples: Vec<f32>,
    pub rs_outer_samples: Vec<f32>,
    pub glow_phase: f32,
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

fn live_state_to_macro_bits(st: &DInputState) -> u16 {
    let mut bits = 0u16;
    for &(name, bit) in COMBO_BITS {
        if st.is_pressed(name) {
            bits |= bit as u16;
        }
    }
    bits
}

pub fn profiles_dir() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("ultimate2-gpui").join("profiles")
}

/// Computes average radial circularity error (%) from outer stick samples (`r >= 0.80`).
pub fn circularity_error_pct(samples: &[f32]) -> Option<f32> {
    if samples.len() < 8 {
        return None;
    }
    let sum_err: f32 = samples.iter().map(|&r| (r - 1.0).abs()).sum();
    Some((sum_err / samples.len() as f32) * 100.0)
}

impl UltimateApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut imu_history = VecDeque::with_capacity(64);
        for _ in 0..48 {
            imu_history.push_back([0.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
        }
        let mut app = Self {
            focus_handle: cx.focus_handle(),
            active_tab: AppTab::Mapping,
            controller_side: ControllerSide::Front,
            rgb_tab: RgbModeTab::Default,
            selected_button: None,
            combo_mode: false,
            selected_macro: 0,
            selected_macro_step: None,
            recording_macro: false,
            last_record_at: None,
            prev_recorded_bits: 0,
            rgb_brush_color: 0x5ac8fa,
            rgb_edit_bg: false,
            rgb_mirror_mode: false,
            imu_simulate: false,
            imu_live_hardware: false,
            low_battery_notified: false,
            editing_profile_idx: None,
            editing_macro_idx: None,
            editing_name_buf: String::new(),
            config: ConfigRecord::default(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            library_entries: list_library_profiles(),
            connection: None,
            discovered_devices: Vec::new(),
            device_info: DeviceInfo::default(),
            live_state: None,
            dirty: false,
            toast: None,
            toast_expires_at: None,
            poll_intervals_ms: VecDeque::with_capacity(64),
            imu_history,
            ls_trail: VecDeque::with_capacity(180),
            rs_trail: VecDeque::with_capacity(180),
            ls_outer_samples: Vec::with_capacity(256),
            rs_outer_samples: Vec::with_capacity(256),
            glow_phase: 0.0,
        };
        app.try_auto_connect(cx);
        app.start_input_loop(cx);
        app
    }

    pub fn start_input_loop(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let mut ticks: u32 = 0;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let keep_going = this.update(cx, |app, cx| {
                    ticks = ticks.wrapping_add(1);
                    let mut needs_notify = false;

                    // Smooth ~30fps linear edge glow phase for the gamepad stage
                    if ticks.is_multiple_of(2) && app.active_tab == AppTab::Mapping {
                        app.glow_phase = (app.glow_phase + 0.0045) % 1.0;
                        needs_notify = true;
                    }

                    // Auto-dismiss expired toast banner
                    if let Some(exp) = app.toast_expires_at {
                        if Instant::now() >= exp {
                            app.toast = None;
                            app.toast_expires_at = None;
                            needs_notify = true;
                        }
                    }

                    // Hot-unplug check (~1x/sec) and periodic battery refresh (~15s)
                    let mut unplugged = false;
                    if let Some(ref mut conn) = app.connection {
                        if ticks.is_multiple_of(60) && !conn.check_device_present() {
                            unplugged = true;
                        } else {
                            if ticks.is_multiple_of(900) && !app.recording_macro {
                                if let Some(bat) = conn.refresh_battery() {
                                    if app.device_info.battery != Some(bat) {
                                        app.device_info.battery = Some(bat);
                                        needs_notify = true;
                                    }
                                }
                            }
                            let changed = conn.poll_live_input();
                            if conn.is_disconnected() {
                                unplugged = true;
                            } else if changed {
                                let st = conn.live_state.clone();
                                app.poll_intervals_ms = conn.poll_intervals_ms.clone();

                                // Stick circularity trails
                                let lx = ((st.lx as f32 - 128.0) / 128.0).clamp(-1.25, 1.25);
                                let ly = ((st.ly as f32 - 128.0) / 128.0).clamp(-1.25, 1.25);
                                let lr = (lx * lx + ly * ly).sqrt();
                                if lr > 0.08 {
                                    if app.ls_trail.len() >= 160 {
                                        app.ls_trail.pop_front();
                                    }
                                    app.ls_trail.push_back((lx, ly));
                                    if lr >= 0.80 && app.ls_outer_samples.len() < 400 {
                                        app.ls_outer_samples.push(lr);
                                    }
                                }
                                let rx = ((st.rx as f32 - 128.0) / 128.0).clamp(-1.25, 1.25);
                                let ry = ((st.ry as f32 - 128.0) / 128.0).clamp(-1.25, 1.25);
                                let rr = (rx * rx + ry * ry).sqrt();
                                if rr > 0.08 {
                                    if app.rs_trail.len() >= 160 {
                                        app.rs_trail.pop_front();
                                    }
                                    app.rs_trail.push_back((rx, ry));
                                    if rr >= 0.80 && app.rs_outer_samples.len() < 400 {
                                        app.rs_outer_samples.push(rr);
                                    }
                                }

                                // Live Macro Recording (captures presses and release gaps)
                                if app.recording_macro {
                                    let bits = live_state_to_macro_bits(&st);
                                    if bits != app.prev_recorded_bits {
                                        let now = Instant::now();
                                        let dt = app
                                            .last_record_at
                                            .map(|t| {
                                                now.duration_since(t)
                                                    .as_millis()
                                                    .clamp(15, 2000)
                                                    as u16
                                            })
                                            .unwrap_or(50);
                                        app.last_record_at = Some(now);
                                        let sel = app.selected_macro.min(3);
                                        let slot_idx = (app.config.cur_slot as usize).min(2);
                                        let steps = &mut app.config.slots[slot_idx].macros[sel].steps;
                                        if bits != 0 && steps.len() < 200 {
                                            steps.push(MacroStep {
                                                duration_ms: dt,
                                                buttons: bits,
                                                ..Default::default()
                                            });
                                            app.dirty = true;
                                        } else if bits == 0 && !steps.is_empty() {
                                            // Update previous step's actual hold duration on release
                                            if let Some(last) = steps.last_mut() {
                                                last.duration_ms = dt;
                                                app.dirty = true;
                                            }
                                        }
                                    }
                                    app.prev_recorded_bits = bits;
                                }

                                // Real 6-axis IMU telemetry from DInput reports (or optional stick preview)
                                if let Some(sample) = st.imu {
                                    app.imu_live_hardware = true;
                                    if app.imu_history.len() >= 48 {
                                        app.imu_history.pop_front();
                                    }
                                    app.imu_history.push_back(sample);
                                } else if app.imu_simulate {
                                    app.imu_live_hardware = false;
                                    let gx = rx * 180.0;
                                    let gy = ry * 180.0;
                                    let gz = lx * 120.0;
                                    let ax = lx * 1.2;
                                    let ay = ly * 1.2;
                                    let az = 1.0 - (st.rt as f32 / 255.0) * 0.4
                                        + (st.lt as f32 / 255.0) * 0.4;
                                    if app.imu_history.len() >= 48 {
                                        app.imu_history.pop_front();
                                    }
                                    app.imu_history.push_back([gx, gy, gz, ax, ay, az]);
                                }

                                app.live_state = Some(st);
                                app.device_info.battery = conn.info.battery;
                                if let Some(bat) = conn.info.battery {
                                    if bat <= 15 && !app.low_battery_notified {
                                        app.low_battery_notified = true;
                                        send_desktop_notification(
                                            "Controller Battery Low",
                                            &format!(
                                                "{} battery is at {}%. Connect USB or dock to charge.",
                                                app.device_info.model_name, bat
                                            ),
                                        );
                                    } else if bat >= 25 {
                                        app.low_battery_notified = false;
                                    }
                                }
                                needs_notify = true;
                            }
                        }
                    } else if ticks.is_multiple_of(120) {
                        app.try_auto_connect(cx);
                        return;
                    }

                    if unplugged {
                        app.connection = None;
                        app.live_state = None;
                        app.poll_intervals_ms.clear();
                        app.device_info = DeviceInfo::default();
                        app.discovered_devices = discover_devices();
                        app.recording_macro = false;
                        app.set_toast("Controller disconnected — Preview Mode", cx);
                        return;
                    }

                    if needs_notify {
                        cx.notify();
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

    pub fn push_undo_snapshot(&mut self) {
        if self.undo_stack.len() >= MAX_UNDO_HISTORY {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.config.clone());
        self.redo_stack.clear();
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(self.config.clone());
            self.config = prev;
            self.dirty = true;
            self.set_toast("Undid last change (Ctrl+Z)", cx);
        } else {
            self.set_toast("Nothing to undo", cx);
        }
    }

    pub fn redo(&mut self, cx: &mut Context<Self>) {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.config.clone());
            self.config = next;
            self.dirty = true;
            self.set_toast("Redid change (Ctrl+Y)", cx);
        } else {
            self.set_toast("Nothing to redo", cx);
        }
    }

    pub fn refresh_library(&mut self) {
        self.library_entries = list_library_profiles();
    }

    pub fn save_slot_to_library(&mut self, idx: usize, cx: &mut Context<Self>) {
        let s = idx.min(2);
        let slot_name = self.config.slots[s].name.clone();
        match save_slot_to_library(&self.config.slots[s]) {
            Ok(path) => {
                self.refresh_library();
                self.set_toast(format!("Saved '{}' to library ({})", slot_name, path.display()), cx);
            }
            Err(e) => self.set_toast(e, cx),
        }
    }

    pub fn load_library_into_slot(&mut self, path: &Path, dst_slot: usize, cx: &mut Context<Self>) {
        let dst = dst_slot.min(2);
        match load_slot_from_library(path) {
            Ok(loaded) => {
                self.push_undo_snapshot();
                let name = loaded.name.clone();
                self.config.slots[dst] = loaded;
                self.dirty = true;
                self.set_toast(format!("Loaded '{}' into S{}", name, dst + 1), cx);
            }
            Err(e) => self.set_toast(e, cx),
        }
    }

    pub fn delete_library_entry(&mut self, path: &Path, cx: &mut Context<Self>) {
        match delete_library_profile(path) {
            Ok(()) => {
                self.refresh_library();
                self.set_toast("Deleted profile from library", cx);
            }
            Err(e) => self.set_toast(e, cx),
        }
    }

    pub fn apply_builtin_preset(&mut self, preset_id: &str, dst_slot: usize, cx: &mut Context<Self>) {
        let dst = dst_slot.min(2);
        self.push_undo_snapshot();
        let preset = build_preset(preset_id);
        let name = preset.name.clone();
        self.config.slots[dst] = preset;
        self.dirty = true;
        self.set_toast(format!("Applied preset '{}' to S{}", name, dst + 1), cx);
    }

    pub fn backup_all_slots(&mut self, cx: &mut Context<Self>) {
        match save_full_backup(&self.config) {
            Ok(path) => self.set_toast(format!("Full 3-slot backup saved to {}", path.display()), cx),
            Err(e) => self.set_toast(e, cx),
        }
    }

    pub fn restore_all_slots(&mut self, cx: &mut Context<Self>) {
        match load_full_backup() {
            Ok(restored) => {
                self.push_undo_snapshot();
                self.config = restored;
                self.dirty = true;
                self.set_toast("Restored all 3 slots from backup (Apply to flash)", cx);
            }
            Err(e) => self.set_toast(e, cx),
        }
    }

    pub fn mark_dirty(&mut self, cx: &mut Context<Self>) {
        self.dirty = true;
        cx.notify();
    }

    pub fn set_toast(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        self.toast = Some(msg.into());
        self.toast_expires_at = Some(Instant::now() + Duration::from_secs(4));
        cx.notify();
    }

    pub fn reset_stick_trails(&mut self, cx: &mut Context<Self>) {
        self.ls_trail.clear();
        self.rs_trail.clear();
        self.ls_outer_samples.clear();
        self.rs_outer_samples.clear();
        self.set_toast("Stick circularity trail reset", cx);
    }

    pub fn toggle_macro_recording(&mut self, cx: &mut Context<Self>) {
        self.recording_macro = !self.recording_macro;
        self.last_record_at = Some(Instant::now());
        self.prev_recorded_bits = 0;
        if self.recording_macro {
            self.set_toast("Recording macro — press buttons on controller", cx);
        } else {
            self.set_toast("Macro recording stopped", cx);
        }
    }

    pub fn test_rumble(&mut self, left_pct: u8, right_pct: u8, cx: &mut Context<Self>) {
        let Some(ref conn) = self.connection else {
            self.set_toast("Connect controller to test rumble", cx);
            return;
        };
        match conn.test_rumble(left_pct, right_pct, 350) {
            Ok(()) => self.set_toast(
                format!("Rumble pulse L:{left_pct}% R:{right_pct}%"),
                cx,
            ),
            Err(e) => self.set_toast(format!("Rumble test failed: {e}"), cx),
        }
    }

    pub fn select_profile(&mut self, idx: usize, cx: &mut Context<Self>) {
        let s = idx.min(2);
        self.config.cur_slot = s as u16;
        self.config.slots[s].enabled = true;
        self.selected_macro_step = None;
        let name = self.current_slot().name.clone();
        if let Some(ref mut conn) = self.connection {
            if conn.info.can_write_config {
                match conn.switch_profile(s) {
                    Ok(()) => {
                        self.dirty = false;
                        self.set_toast(format!("Slot {} active ({name})", s + 1), cx);
                    }
                    Err(e) => {
                        self.dirty = true;
                        self.set_toast(format!("Slot switch error: {e}"), cx);
                    }
                }
                return;
            }
        }
        self.set_toast(format!("Slot {}: {name}", s + 1), cx);
    }

    pub fn start_rename_profile(&mut self, idx: usize, cx: &mut Context<Self>) {
        let s = idx.min(2);
        self.editing_macro_idx = None;
        self.editing_profile_idx = Some(s);
        self.editing_name_buf = self.config.slots[s].name.clone();
        cx.notify();
    }

    pub fn commit_rename_profile(&mut self, cx: &mut Context<Self>) {
        if let Some(idx) = self.editing_profile_idx.take() {
            let new_name: String = self.editing_name_buf.trim().chars().take(15).collect();
            if !new_name.is_empty() {
                self.push_undo_snapshot();
                self.config.slots[idx.min(2)].name = new_name;
                self.dirty = true;
                self.set_toast(format!("Renamed Slot {}", idx + 1), cx);
                return;
            }
        }
        cx.notify();
    }

    pub fn start_rename_macro(&mut self, idx: usize, cx: &mut Context<Self>) {
        let m_idx = idx.min(3);
        self.editing_profile_idx = None;
        self.editing_macro_idx = Some(m_idx);
        let current = self.current_slot().macros[m_idx].name.clone();
        self.editing_name_buf = if current.trim().is_empty() {
            format!("Macro {}", m_idx + 1)
        } else {
            current
        };
        cx.notify();
    }

    pub fn commit_rename_macro(&mut self, cx: &mut Context<Self>) {
        if let Some(idx) = self.editing_macro_idx.take() {
            let new_name: String = self.editing_name_buf.trim().chars().take(15).collect();
            self.push_undo_snapshot();
            self.current_slot_mut().macros[idx.min(3)].name = new_name;
            self.dirty = true;
            self.set_toast(format!("Renamed Macro {}", idx + 1), cx);
            return;
        }
        cx.notify();
    }

    pub fn copy_profile_slot(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        let src = from.min(2);
        let dst = to.min(2);
        if src == dst {
            return;
        }
        self.push_undo_snapshot();
        let mut cloned = self.config.slots[src].clone();
        cloned.name = format!("{} Copy", cloned.name.chars().take(10).collect::<String>());
        self.config.slots[dst] = cloned;
        self.dirty = true;
        self.set_toast(format!("Copied S{} -> S{}", src + 1, dst + 1), cx);
    }

    pub fn export_profile_json(&mut self, idx: usize, cx: &mut Context<Self>) {
        let s = idx.min(2);
        let dir = profiles_dir();
        if let Err(e) = fs::create_dir_all(&dir) {
            self.set_toast(format!("Export failed: {e}"), cx);
            return;
        }
        let slot = &self.config.slots[s];
        let path = dir.join(format!("slot{}.json", s + 1));
        match slot.to_json_pretty() {
            Ok(json) => match fs::write(&path, json) {
                Ok(()) => self.set_toast(format!("Exported to {}", path.display()), cx),
                Err(e) => self.set_toast(format!("Export write error: {e}"), cx),
            },
            Err(e) => self.set_toast(format!("Serialize error: {e}"), cx),
        }
    }

    pub fn import_profile_json(&mut self, idx: usize, cx: &mut Context<Self>) {
        let s = idx.min(2);
        let dir = profiles_dir();
        let path = dir.join(format!("slot{}.json", s + 1));
        match fs::read_to_string(&path) {
            Ok(text) => match ProfileSlot::from_json(&text) {
                Ok(imported) => {
                    self.push_undo_snapshot();
                    self.config.slots[s] = imported;
                    self.dirty = true;
                    self.set_toast(format!("Imported {} into S{}", path.display(), s + 1), cx);
                }
                Err(e) => self.set_toast(format!("Invalid JSON: {e}"), cx),
            },
            Err(_) => self.set_toast(
                format!("No file at {} (Export first)", path.display()),
                cx,
            ),
        }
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
                        self.set_toast(format!("Mapping saved to S{}", slot_idx + 1), cx);
                    }
                    Err(e) => {
                        self.dirty = true;
                        self.set_toast(format!("Write error: {e}"), cx);
                    }
                }
                return;
            }
        }
        self.dirty = true;
        self.set_toast("Preview Mode (no hardware write)", cx);
    }

    pub fn apply_led_now(&mut self, cx: &mut Context<Self>) {
        let slot_idx = (self.config.cur_slot as usize).min(2);
        let theme = self.config.active_theme;
        if theme != LedTheme::Off {
            self.config.slots[slot_idx].enabled = true;
        }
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
                        self.set_toast(format!("RGB: {}", theme.label()), cx);
                    }
                    Err(e) => {
                        self.dirty = true;
                        self.set_toast(format!("RGB write error: {e}"), cx);
                    }
                }
                return;
            }
        }
        self.dirty = true;
        self.set_toast(format!("RGB Preview: {}", theme.label()), cx);
    }

    fn finish_connect(&mut self, mut conn: ControllerConnection, cx: &mut Context<Self>) {
        if conn.info.can_write_config {
            if let Some(raw) = conn.read_config() {
                if let Some(mut decoded) = ConfigRecord::decode(&raw) {
                    if let Some(t) = conn.get_led_theme() {
                        decoded.active_theme = t;
                        self.rgb_tab = if t == LedTheme::Custom {
                            RgbModeTab::Custom
                        } else {
                            RgbModeTab::Default
                        };
                    }
                    conn.load_all_macros(&mut decoded);
                    self.config = decoded;
                }
            }
        }
        let msg = if conn.info.permission_note.is_some() {
            "Permission denied on /dev/hidraw — see Device tab".to_string()
        } else {
            format!("Connected: {}", conn.info.model_name)
        };
        self.device_info = conn.info.clone();
        self.connection = Some(conn);
        self.poll_intervals_ms.clear();
        self.dirty = false;
        self.set_toast(msg, cx);
    }

    pub fn try_auto_connect(&mut self, cx: &mut Context<Self>) {
        self.discovered_devices = discover_devices();
        if let Some(first) = self.discovered_devices.first().cloned() {
            if let Some(conn) = ControllerConnection::connect_to_device(&first) {
                self.finish_connect(conn, cx);
                return;
            }
        }
        self.connection = None;
        self.live_state = None;
        self.poll_intervals_ms.clear();
        self.device_info = DeviceInfo::default();
        self.set_toast("No controller found — Preview Mode", cx);
    }

    pub fn connect_discovered_index(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(dev) = self.discovered_devices.get(idx).cloned() else {
            return;
        };
        // Drop old connection first so its fd & reader thread are cleanly released.
        self.connection = None;
        if let Some(conn) = ControllerConnection::connect_to_device(&dev) {
            self.finish_connect(conn, cx);
        } else {
            self.set_toast(format!("Failed to open {}", dev.hidraw_path.display()), cx);
        }
    }

    pub fn toggle_selected_button(&mut self, idx: usize, cx: &mut Context<Self>) {
        if self.selected_button == Some(idx) {
            self.selected_button = None;
        } else {
            self.selected_button = Some(idx);
            let code = self.current_slot().mappings[idx];
            let all_combo_mask: u32 = COMBO_BITS.iter().fold(0u32, |acc, &(_, b)| acc | b);
            self.combo_mode =
                code != 0 && (code & !all_combo_mask) == 0 && code.count_ones() > 1;
        }
        cx.notify();
    }

    pub fn sync_to_controller(&mut self, cx: &mut Context<Self>) {
        let Some(ref mut conn) = self.connection else {
            self.set_toast("No hardware connected", cx);
            return;
        };
        if !conn.info.can_write_config {
            self.set_toast("Read-only connection mode", cx);
            return;
        }
        let encoded = self
            .config
            .encode_with_size(conn.raw_config.as_deref(), conn.cfg_size);
        match conn.write_config(&encoded) {
            Ok(()) => {
                let macro_res = conn.save_all_macros(&self.config);
                let _ = conn.set_led_theme(self.config.active_theme);
                self.dirty = false;
                match macro_res {
                    Ok(()) => self.set_toast("All slots & macros synced to flash", cx),
                    Err(e) => self.set_toast(format!("Config synced; macro warning: {e}"), cx),
                }
            }
            Err(e) => {
                self.set_toast(format!("Sync error: {e}"), cx);
            }
        }
    }

    fn handle_key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        // Inline profile or macro name editor captures typing
        if self.editing_profile_idx.is_some() || self.editing_macro_idx.is_some() {
            let key = event.keystroke.key.as_str();
            match key {
                "enter" => {
                    if self.editing_profile_idx.is_some() {
                        self.commit_rename_profile(cx);
                    } else {
                        self.commit_rename_macro(cx);
                    }
                }
                "escape" => {
                    self.editing_profile_idx = None;
                    self.editing_macro_idx = None;
                    cx.notify();
                }
                "backspace" => {
                    self.editing_name_buf.pop();
                    cx.notify();
                }
                _ => {
                    if let Some(ref ch) = event.keystroke.key_char {
                        if self.editing_name_buf.chars().count() < 15
                            && !ch.chars().any(|c| c.is_control())
                        {
                            self.editing_name_buf.push_str(ch);
                            cx.notify();
                        }
                    }
                }
            }
            return;
        }

        let mods = &event.keystroke.modifiers;
        let key = event.keystroke.key.as_str();
        if (mods.control || mods.platform) && key == "s" {
            self.sync_to_controller(cx);
        } else if (mods.control || mods.platform) && key == "z" {
            if mods.shift {
                self.redo(cx);
            } else {
                self.undo(cx);
            }
        } else if (mods.control || mods.platform) && key == "y" {
            self.redo(cx);
        } else if !mods.control && !mods.alt && !mods.platform {
            match key {
                "escape" if self.active_tab == AppTab::Mapping && self.selected_button.is_some() => {
                    self.selected_button = None;
                    cx.notify();
                }
                "1" => self.select_profile(0, cx),
                "2" => self.select_profile(1, cx),
                "3" => self.select_profile(2, cx),
                "r" => self.try_auto_connect(cx),
                _ => {}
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
                this.selected_button = None;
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

    /// Minimal top-edge HUD
    fn render_top_perimeter(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cur_slot = (self.config.cur_slot as usize).min(2);
        let transport = self.device_info.transport;
        let transport_pill = match transport {
            Transport::Usb => "USB",
            Transport::Dongle24G => "2.4G",
            Transport::Bluetooth => "BT",
            Transport::Demo => "PREVIEW",
        };
        let bat_text = self
            .device_info
            .battery
            .map(|b| format!("{b}%"))
            .unwrap_or_else(|| "—".to_string());

        div()
            .w_full()
            .h(px(48.0))
            .flex_shrink_0()
            .px(px(18.0))
            .flex()
            .flex_row()
            .justify_between()
            .items_center()
            // Top-left cluster: Profile name + S1|S2|S3 + Apply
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
                            .child(if self.dirty { "Apply (Ctrl+S)" } else { "Synced" })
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
                            .text_color(if transport == Transport::Demo {
                                text_muted()
                            } else {
                                text_secondary()
                            })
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
                            .text_color(if self.device_info.battery.is_some() {
                                accent_blue()
                            } else {
                                text_muted()
                            })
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

    /// Minimal left-edge HUD: bottom-anchored System icons (Slots/Device) + hardware status badge
    fn render_left_edge(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let active = self.active_tab;
        let transport = self.device_info.transport;
        let is_live = transport != Transport::Demo;
        let badge_status = if self.device_info.permission_note.is_some() {
            "PERM"
        } else if is_live {
            transport.short_label()
        } else {
            "DEMO"
        };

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
            .child(div().w(px(28.0)).h(px(1.0)).bg(border_subtle()))
            .child(
                div()
                    .id("bottom-left-device-badge")
                    .w(px(52.0))
                    .py(px(7.0))
                    .rounded(px(3.0))
                    .bg(bg_card())
                    .border_1()
                    .border_color(if self.device_info.permission_note.is_some() {
                        accent_amber()
                    } else if is_live {
                        accent_blue()
                    } else {
                        border_subtle()
                    })
                    .cursor_pointer()
                    .hover(|s| s.border_color(accent_blue()))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(3.0))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.active_tab = AppTab::Settings;
                        this.selected_button = None;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w(px(6.0))
                            .h(px(6.0))
                            .rounded(px(1.0))
                            .bg(if self.device_info.permission_note.is_some() {
                                accent_amber()
                            } else if is_live {
                                accent_green()
                            } else {
                                text_muted()
                            }),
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
                            .child(badge_status),
                    ),
            )
    }

    /// Layered gaming-themed ambient gradient & tactical cyber-grid backdrop.
    fn render_gaming_backdrop(&self) -> impl IntoElement {
        let accent_hex = {
            let c = self.current_slot().led_dynamic_color & 0x00FF_FFFF;
            if c == 0 {
                0x5ac8fa
            } else {
                c
            }
        };

        div()
            .absolute()
            .inset_0()
            .size_full()
            .overflow_hidden()
            // Layer 1: Deep midnight-navy to obsidian diagonal gradient
            .bg(linear_gradient(
                145.0,
                linear_color_stop(rgb(0x0b1222), 0.0),
                linear_color_stop(rgb(0x06080f), 1.0),
            ))
            // Layer 2: Subtle cyber-cyan to gaming-violet cross-gradient sheen
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .size_full()
                    .bg(linear_gradient(
                        38.0,
                        linear_color_stop(rgba(0x132c4740), 0.0),
                        linear_color_stop(rgba(0x28134538), 1.0),
                    )),
            )
            // Layer 3: Canvas with ambient radial spotlights, tactical grid & corner HUD accents
            .child(
                canvas(
                    move |_bounds, _, _| (),
                    move |bounds, (), window, _| {
                        let ox = f32::from(bounds.origin.x);
                        let oy = f32::from(bounds.origin.y);
                        let w = f32::from(bounds.size.width).max(1.0);
                        let h = f32::from(bounds.size.height).max(1.0);

                        let paint_soft_glow =
                            |window: &mut Window,
                             cx: f32,
                             cy: f32,
                             rx: f32,
                             ry: f32,
                             color_hex: u32,
                             peak_alpha: u8,
                             rings: usize| {
                                for r_idx in (1..=rings).rev() {
                                    let frac = r_idx as f32 / rings as f32;
                                    let falloff = (1.0 - frac * 0.85).powf(2.0);
                                    let a = ((peak_alpha as f32) * falloff).round().clamp(1.0, 255.0)
                                        as u8;
                                    let cur_rx = rx * frac;
                                    let cur_ry = ry * frac;
                                    let mut pb = PathBuilder::fill();
                                    let segs = 36;
                                    for i in 0..=segs {
                                        let ang = (i as f32 / segs as f32) * std::f32::consts::TAU;
                                        let px_pt = ox + cx + ang.cos() * cur_rx;
                                        let py_pt = oy + cy + ang.sin() * cur_ry;
                                        if i == 0 {
                                            pb.move_to(point(px(px_pt), px(py_pt)));
                                        } else {
                                            pb.line_to(point(px(px_pt), px(py_pt)));
                                        }
                                    }
                                    pb.close();
                                    if let Ok(path) = pb.build() {
                                        window.paint_path(path, rgba_with_alpha(color_hex, a));
                                    }
                                }
                            };

                        // Ambient gaming spotlights
                        // 1. Top-center ice-blue/accent hero glow behind controller stage
                        paint_soft_glow(window, w * 0.50, h * 0.24, w * 0.42, h * 0.34, accent_hex, 18, 8);
                        // 2. Bottom-right electric violet gaming atmosphere
                        paint_soft_glow(window, w * 0.86, h * 0.84, w * 0.34, h * 0.36, 0x7c3aed, 16, 7);
                        // 3. Bottom-left deep sapphire aura
                        paint_soft_glow(window, w * 0.12, h * 0.80, w * 0.30, h * 0.34, 0x1d4ed8, 15, 7);

                        // Subtle tactical grid lines
                        let step = 40.0f32;
                        let grid_color = rgba(0x5ac8fa09);
                        let mut x = step;
                        while x < w {
                            let mut pb = PathBuilder::stroke(px(1.0));
                            pb.move_to(point(px(ox + x), px(oy)));
                            pb.line_to(point(px(ox + x), px(oy + h)));
                            if let Ok(path) = pb.build() {
                                window.paint_path(path, grid_color);
                            }
                            x += step;
                        }
                        let mut y = step;
                        while y < h {
                            let mut pb = PathBuilder::stroke(px(1.0));
                            pb.move_to(point(px(ox), px(oy + y)));
                            pb.line_to(point(px(ox + w), px(oy + y)));
                            if let Ok(path) = pb.build() {
                                window.paint_path(path, grid_color);
                            }
                            y += step;
                        }

                        // Subtle crosshair ticks at every 3rd grid intersection
                        let cross_step = step * 3.0;
                        let cross_color = rgba(0x5ac8fa18);
                        let mut gx = cross_step;
                        while gx < w {
                            let mut gy = cross_step;
                            while gy < h {
                                let mut pb = PathBuilder::stroke(px(1.0));
                                pb.move_to(point(px(ox + gx - 3.0), px(oy + gy)));
                                pb.line_to(point(px(ox + gx + 3.0), px(oy + gy)));
                                if let Ok(path) = pb.build() {
                                    window.paint_path(path, cross_color);
                                }
                                let mut pb2 = PathBuilder::stroke(px(1.0));
                                pb2.move_to(point(px(ox + gx), px(oy + gy - 3.0)));
                                pb2.line_to(point(px(ox + gx), px(oy + gy + 3.0)));
                                if let Ok(path) = pb2.build() {
                                    window.paint_path(path, cross_color);
                                }
                                gy += cross_step;
                            }
                            gx += cross_step;
                        }

                        // Subtle diagonal tech accent lines in top-right and bottom-left
                        let diag_color = rgba(0x5ac8fa12);
                        for i in 0..3 {
                            let off = i as f32 * 18.0;
                            let mut pb = PathBuilder::stroke(px(1.0));
                            pb.move_to(point(px(ox + w - 160.0 + off), px(oy)));
                            pb.line_to(point(px(ox + w), px(oy + 160.0 - off)));
                            if let Ok(path) = pb.build() {
                                window.paint_path(path, diag_color);
                            }

                            let mut pb2 = PathBuilder::stroke(px(1.0));
                            pb2.move_to(point(px(ox), px(oy + h - 140.0 + off)));
                            pb2.line_to(point(px(ox + 140.0 - off), px(oy + h)));
                            if let Ok(path) = pb2.build() {
                                window.paint_path(path, diag_color);
                            }
                        }
                    },
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
    }

    /// Minimal right-edge HUD: two floating categorical icon clusters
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
            .child(div().w(px(28.0)).h(px(1.0)).bg(border_subtle()))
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.focus_handle.is_focused(window) {
            window.focus(&self.focus_handle, cx);
        }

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

        let toast_msg = self.toast.clone();

        div()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .size_full()
            .bg(bg_main())
            .text_color(text_primary())
            .flex()
            .flex_col()
            .overflow_hidden()
            .relative()
            .child(self.render_gaming_backdrop())
            .child(
                div()
                    .relative()
                    .size_full()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(self.render_top_perimeter(cx))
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
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.active_tab == AppTab::Mapping
                                            && this.selected_button.is_some()
                                        {
                                            this.selected_button = None;
                                            cx.notify();
                                        }
                                    }))
                                    .child(content),
                            )
                            .child(self.render_right_edge(cx)),
                    ),
            )
            // Floating auto-dismissing toast notification
            .when_some(toast_msg, |el, msg| {
                let is_err = msg.contains("error")
                    || msg.contains("Error")
                    || msg.contains("failed")
                    || msg.contains("denied");
                el.child(
                    div()
                        .id("floating-toast")
                        .absolute()
                        .bottom(px(16.0))
                        .right(px(84.0))
                        .px(px(12.0))
                        .py(px(7.0))
                        .rounded(px(4.0))
                        .bg(if is_err {
                            rgb(0x2a1418)
                        } else {
                            bg_card_hover()
                        })
                        .border_1()
                        .border_color(if is_err { accent_red() } else { accent_blue() })
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toast = None;
                            this.toast_expires_at = None;
                            cx.notify();
                        }))
                        .text_xs()
                        .font_family(mono_font())
                        .text_color(if is_err { accent_red() } else { text_primary() })
                        .child(msg),
                )
            })
    }
}
