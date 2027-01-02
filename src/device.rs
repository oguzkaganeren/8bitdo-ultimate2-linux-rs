//! Device discovery, auto-connect, and direct Linux `/dev/hidraw` + `/dev/input` I/O.
//!
//! No udev rules script is ever required or installed by this application:
//! on startup and continuously in the background, we scan `/sys/class/hidraw` for
//! USB (`2dc8:310b`), 2.4GHz dongle (`2dc8:6013`), and Bluetooth / DInput
//! (`2dc8:6012`, `2dc8:3106`, `2dc8:6007`, `2dc8:3012`, `2dc8:3013`) controllers,
//! automatically opening accessible nodes directly.

#![allow(dead_code)]

use crate::protocol::{
    build_request, crc16_modbus, decode_macro_steps, encode_macro_steps, led_section_offsets,
    parse_dinput, parse_reply, ConfigRecord, DInputState, LedTheme, MacroStep, ProfileSlot,
    ANSWER_PAD, ANSWER_VERSION, CFG_SIZE, CFG_SIZE_U2_BT, CHUNK, CMD_COMMIT, CMD_GET_THEME,
    CMD_INFO, CMD_LIVE, CMD_MACRO_ERASE, CMD_MACRO_READ, CMD_MACRO_WRITE, CMD_READ, CMD_REPORT,
    CMD_SET_THEME, CMD_WRITE, COMMIT_KEY, COMMIT_KEY_BT, MACRO_AREA, MACRO_CHUNK,
    MODEL_U2_BT_DONGLE, MODEL_U2_BT_WIRED, PID_24G, PID_24G_DONGLE, PID_24G_IDLE, PID_BT_CONFIG,
    PID_BT_XINPUT, PID_U2_DINPUT, PID_U2_DONGLE, PID_U2_USB_XINPUT, QUERY_PAD, QUERY_VERSION,
    REPORT_SIZE, VID,
};
use std::collections::VecDeque;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    Usb,
    Dongle24G,
    Bluetooth,
    Demo,
}

impl Transport {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Usb => "USB Cable",
            Self::Dongle24G => "2.4GHz Receiver",
            Self::Bluetooth => "Bluetooth",
            Self::Demo => "Preview Mode",
        }
    }

    pub fn short_label(&self) -> &'static str {
        match self {
            Self::Usb => "USB",
            Self::Dongle24G => "2.4G",
            Self::Bluetooth => "BT",
            Self::Demo => "DEMO",
        }
    }
}

#[derive(Debug, Clone)]
pub struct DiscoveredDevice {
    pub hidraw_path: PathBuf,
    pub js_path: Option<PathBuf>,
    pub event_path: Option<PathBuf>,
    pub vid: u16,
    pub pid: u16,
    pub bus: u16,
    pub transport: Transport,
    pub has_config_channel: bool,
    pub permission_denied: bool,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct DeviceInfo {
    pub firmware: String,
    pub dongle_firmware: Option<String>,
    pub edition: u8,
    pub battery: Option<u8>,
    pub transport: Transport,
    pub model_name: String,
    pub device_path: String,
    pub pid: u16,
    pub can_write_config: bool,
    pub permission_note: Option<String>,
}

impl Default for DeviceInfo {
    fn default() -> Self {
        Self {
            firmware: "1.10".to_string(),
            dongle_firmware: Some("1.06".to_string()),
            edition: 0,
            battery: None,
            transport: Transport::Demo,
            model_name: "8BitDo Ultimate 2 Wireless".to_string(),
            device_path: "No controller connected (preview)".to_string(),
            pid: PID_U2_DINPUT,
            can_write_config: false,
            permission_note: None,
        }
    }
}

struct SharedLiveInput {
    state: DInputState,
    dirty: bool,
    disconnected: bool,
    poll_intervals_ms: VecDeque<f32>,
}

fn read_bytes(path: impl AsRef<Path>) -> Vec<u8> {
    fs::read(path).unwrap_or_default()
}

fn read_string(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

fn find_input_node_by_prefix(usb_dir: &Path, prefix: &str) -> Option<PathBuf> {
    let usb_canon = fs::canonicalize(usb_dir).ok()?;
    let entries = fs::read_dir("/sys/class/input").ok()?;
    let mut names: Vec<_> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with(prefix) {
                Some((name, e.path()))
            } else {
                None
            }
        })
        .collect();
    names.sort_by(|a, b| a.0.cmp(&b.0));

    for (name, path) in names {
        if let Ok(target) = fs::canonicalize(path.join("device")) {
            if target.starts_with(&usb_canon) {
                return Some(PathBuf::from(format!("/dev/input/{name}")));
            }
        }
    }
    None
}

/// Look up a Linux kernel `/sys/class/power_supply` battery matching an 8BitDo HID device (e.g. Bluetooth HID Battery service).
fn read_sysfs_battery_for_8bitdo() -> Option<u8> {
    let entries = fs::read_dir("/sys/class/power_supply").ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        let model = read_string(p.join("model_name")).to_ascii_lowercase();
        let uevent = read_string(p.join("device/uevent")).to_ascii_lowercase();
        let is_8bitdo = name.contains("2dc8")
            || model.contains("8bitdo")
            || uevent.contains("2dc8")
            || uevent.contains("8bitdo");
        if !is_8bitdo {
            continue;
        }
        if let Ok(cap) = read_string(p.join("capacity")).trim().parse::<u8>() {
            if cap <= 100 {
                return Some(cap);
            }
        }
    }
    None
}

/// Scan `/sys/class/hidraw` for any 8BitDo controller across USB, 2.4GHz dongle, and Bluetooth.
pub fn discover_devices() -> Vec<DiscoveredDevice> {
    let mut found = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/class/hidraw") else {
        return found;
    };

    let mut nodes: Vec<_> = entries.flatten().collect();
    nodes.sort_by_key(|e| e.file_name());

    for entry in nodes {
        let sys_dir = entry.path();
        let uevent = read_string(sys_dir.join("device/uevent"));
        let Some(hid_id_line) = uevent.lines().find(|l| l.starts_with("HID_ID=")) else {
            continue;
        };
        let parts: Vec<&str> = hid_id_line["HID_ID=".len()..].split(':').collect();
        if parts.len() != 3 {
            continue;
        }
        let Ok(bus) = u16::from_str_radix(parts[0], 16) else { continue };
        let Ok(vid) = u16::from_str_radix(parts[1], 16) else { continue };
        let Ok(pid) = u16::from_str_radix(parts[2], 16) else { continue };

        if vid != VID || pid == PID_24G_IDLE || pid == 0x301C {
            continue;
        }

        let desc = read_bytes(sys_dir.join("device/report_descriptor"));
        let is_config_page =
            desc.starts_with(&[0x06, 0x7A, 0xFF]) || desc.starts_with(&[0x06, 0xA0, 0xFF]);
        let has_24g_cfg =
            (pid == PID_24G || pid == PID_24G_DONGLE) && desc.windows(2).any(|w| w == [0x85, 0x81]);
        let has_config_channel = is_config_page || has_24g_cfg || pid == PID_BT_CONFIG;

        let transport = if bus == 0x0005 {
            Transport::Bluetooth
        } else if pid == PID_U2_DONGLE || pid == PID_24G_DONGLE {
            Transport::Dongle24G
        } else {
            Transport::Usb
        };

        let hid_name = entry.file_name().to_string_lossy().to_string();
        let hidraw_path = PathBuf::from(format!("/dev/{hid_name}"));
        let usb_dir = fs::canonicalize(sys_dir.join("device"))
            .ok()
            .and_then(|p| p.parent().and_then(|p| p.parent()).map(|p| p.to_path_buf()));
        let js_path = usb_dir
            .as_deref()
            .and_then(|d| find_input_node_by_prefix(d, "js"));
        let event_path = usb_dir
            .as_deref()
            .and_then(|d| find_input_node_by_prefix(d, "event"));

        let name = match pid {
            PID_U2_USB_XINPUT => "8BitDo Ultimate 2 (USB XInput)".to_string(),
            PID_U2_DONGLE => "8BitDo Ultimate 2 (2.4GHz Dongle)".to_string(),
            PID_U2_DINPUT if bus == 0x0005 => "8BitDo Ultimate 2 (Bluetooth)".to_string(),
            PID_U2_DINPUT => "8BitDo Ultimate 2 (DInput / Wireless)".to_string(),
            PID_BT_XINPUT => "8BitDo Ultimate BT (XInput)".to_string(),
            PID_BT_CONFIG => "8BitDo Ultimate BT (Config)".to_string(),
            PID_24G => "8BitDo Ultimate 2.4G".to_string(),
            PID_24G_DONGLE => "8BitDo Ultimate 2.4G Receiver".to_string(),
            _ => format!("8BitDo Controller ({vid:04x}:{pid:04x})"),
        };

        let permission_denied =
            match OpenOptions::new().read(true).write(has_config_channel).open(&hidraw_path) {
                Ok(_) => false,
                Err(e) => e.kind() == io::ErrorKind::PermissionDenied,
            };

        found.push(DiscoveredDevice {
            hidraw_path,
            js_path,
            event_path,
            vid,
            pid,
            bus,
            transport,
            has_config_channel,
            permission_denied,
            name,
        });
    }

    // Prioritize devices that have a config channel and are accessible.
    found.sort_by_key(|d| {
        (
            d.permission_denied,
            !d.has_config_channel,
            match d.transport {
                Transport::Usb => 0,
                Transport::Dongle24G => 1,
                Transport::Bluetooth => 2,
                Transport::Demo => 3,
            },
        )
    });
    found
}

/// Active connection to an 8BitDo controller.
pub struct ControllerConnection {
    pub info: DeviceInfo,
    hidraw: Option<File>,
    event_path: Option<PathBuf>,
    prefixed: bool,
    commit_key: u16,
    pub cfg_size: usize,
    pub raw_config: Option<Vec<u8>>,
    pub live_state: DInputState,
    pub poll_intervals_ms: VecDeque<f32>,
    pub hid_log: VecDeque<String>,
    last_dinput_report: Option<Instant>,
    disconnected: bool,
    shared_js: Option<Arc<Mutex<SharedLiveInput>>>,
    js_stop: Option<Arc<AtomicBool>>,
    js_thread: Option<JoinHandle<()>>,
}

impl Drop for ControllerConnection {
    fn drop(&mut self) {
        if let Some(ref stop) = self.js_stop {
            stop.store(true, Ordering::Relaxed);
        }
        if let Some(handle) = self.js_thread.take() {
            let _ = handle.join();
        }
    }
}

/// Spawns a high-frequency `/dev/input/js*` reader thread that simultaneously acts as
/// XInput keepalive and measures microsecond-accurate inter-report intervals (up to 1000+ Hz).
fn spawn_js_reader(
    mut js_file: File,
) -> (Arc<Mutex<SharedLiveInput>>, Arc<AtomicBool>, JoinHandle<()>) {
    let shared = Arc::new(Mutex::new(SharedLiveInput {
        state: DInputState::default(),
        dirty: false,
        disconnected: false,
        poll_intervals_ms: VecDeque::with_capacity(64),
    }));
    let stop = Arc::new(AtomicBool::new(false));
    let shared_cl = Arc::clone(&shared);
    let stop_cl = Arc::clone(&stop);

    let handle = thread::spawn(move || {
        const JS_BUTTONS: [&str; 11] = [
            "A", "B", "X", "Y", "LB", "RB", "Select", "Start", "Home", "L3", "R3",
        ];
        let mut last_packet_at: Option<Instant> = None;
        let mut ev = [0u8; 8];

        while !stop_cl.load(Ordering::Relaxed) {
            let mut pfd = libc::pollfd {
                fd: js_file.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            let rc = unsafe { libc::poll(&mut pfd, 1, 40) };
            if rc < 0 {
                let err = io::Error::last_os_error();
                if err.raw_os_error() == Some(libc::EINTR) {
                    continue;
                }
                if let Ok(mut guard) = shared_cl.lock() {
                    guard.disconnected = true;
                }
                break;
            }
            if (pfd.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL)) != 0 {
                if let Ok(mut guard) = shared_cl.lock() {
                    guard.disconnected = true;
                }
                break;
            }
            if rc == 0 || (pfd.revents & libc::POLLIN) == 0 {
                continue;
            }

            let now = Instant::now();
            let mut got_event = false;
            let mut fatal_disconnect = false;

            if let Ok(mut guard) = shared_cl.lock() {
                for _ in 0..64 {
                    match js_file.read(&mut ev) {
                        Ok(8) => {
                            let value = i16::from_le_bytes([ev[4], ev[5]]);
                            let ev_type = ev[6] & 0x7F;
                            let number = ev[7] as usize;
                            match ev_type {
                                0x01 => {
                                    if let Some(&name) = JS_BUTTONS.get(number) {
                                        guard.state.set_button(name, value != 0);
                                        got_event = true;
                                    }
                                }
                                0x02 => {
                                    let u8_val =
                                        (((value as i32) + 32768) >> 8).clamp(0, 255) as u8;
                                    match number {
                                        0 => guard.state.lx = u8_val,
                                        1 => guard.state.ly = u8_val,
                                        2 => guard.state.lt = u8_val,
                                        3 => guard.state.rx = u8_val,
                                        4 => guard.state.ry = u8_val,
                                        5 => guard.state.rt = u8_val,
                                        6 => {
                                            guard.state.hat_x = if value < -10000 {
                                                -1
                                            } else if value > 10000 {
                                                1
                                            } else {
                                                0
                                            };
                                        }
                                        7 => {
                                            guard.state.hat_y = if value < -10000 {
                                                -1
                                            } else if value > 10000 {
                                                1
                                            } else {
                                                0
                                            };
                                        }
                                        _ => {}
                                    }
                                    got_event = true;
                                }
                                _ => {}
                            }
                        }
                        Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => break,
                        Err(ref e)
                            if matches!(
                                e.raw_os_error(),
                                Some(libc::ENODEV) | Some(libc::EIO) | Some(libc::EBADF)
                            ) =>
                        {
                            fatal_disconnect = true;
                            break;
                        }
                        _ => break,
                    }
                }

                if fatal_disconnect {
                    guard.disconnected = true;
                    break;
                }

                if got_event {
                    if let Some(prev) = last_packet_at {
                        let dt = now.duration_since(prev).as_secs_f32() * 1000.0;
                        if (0.2..200.0).contains(&dt) {
                            if guard.poll_intervals_ms.len() >= 64 {
                                guard.poll_intervals_ms.pop_front();
                            }
                            guard.poll_intervals_ms.push_back(dt);
                        }
                    }
                    last_packet_at = Some(now);
                    guard.dirty = true;
                }
            }
        }
    });

    (shared, stop, handle)
}

impl ControllerConnection {
    /// Attempt to automatically open the best discovered controller.
    pub fn auto_connect() -> Option<Self> {
        let devices = discover_devices();
        let best = devices.into_iter().next()?;
        Self::connect_to_device(&best)
    }

    /// Connect to a specific discovered controller node.
    pub fn connect_to_device(best: &DiscoveredDevice) -> Option<Self> {
        if best.permission_denied {
            return Some(Self {
                info: DeviceInfo {
                    firmware: "—".to_string(),
                    dongle_firmware: None,
                    edition: 0,
                    battery: None,
                    transport: best.transport,
                    model_name: best.name.clone(),
                    device_path: best.hidraw_path.display().to_string(),
                    pid: best.pid,
                    can_write_config: false,
                    permission_note: Some(format!(
                        "Device detected at {}, but current user cannot open it yet (no read/write permission).",
                        best.hidraw_path.display()
                    )),
                },
                hidraw: None,
                event_path: best.event_path.clone(),
                prefixed: false,
                commit_key: COMMIT_KEY,
                cfg_size: CFG_SIZE,
                raw_config: None,
                live_state: DInputState::default(),
                poll_intervals_ms: VecDeque::with_capacity(64),
                hid_log: VecDeque::with_capacity(64),
                last_dinput_report: None,
                disconnected: false,
                shared_js: None,
                js_stop: None,
                js_thread: None,
            });
        }

        let file = OpenOptions::new()
            .read(true)
            .write(best.has_config_channel)
            .custom_flags(libc::O_NONBLOCK)
            .open(&best.hidraw_path)
            .ok()?;

        // Keep XInput/joystick node open on a high-frequency reader thread so firmware
        // services config requests without stalling AND we get accurate polling rate metrics.
        let (shared_js, js_stop, js_thread) = match best.js_path.as_ref().and_then(|p| {
            OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NONBLOCK)
                .open(p)
                .ok()
        }) {
            Some(js_file) => {
                let (s, stop, handle) = spawn_js_reader(js_file);
                (Some(s), Some(stop), Some(handle))
            }
            None => (None, None, None),
        };

        let prefixed = best.pid == PID_24G || best.pid == PID_24G_DONGLE;
        let commit_key = if best.pid == PID_BT_CONFIG {
            COMMIT_KEY_BT
        } else {
            COMMIT_KEY
        };

        let mut conn = Self {
            info: DeviceInfo {
                firmware: "—".to_string(),
                dongle_firmware: None,
                edition: 0,
                battery: None,
                transport: best.transport,
                model_name: best.name.clone(),
                device_path: best.hidraw_path.display().to_string(),
                pid: best.pid,
                can_write_config: best.has_config_channel,
                permission_note: None,
            },
            hidraw: Some(file),
            event_path: best.event_path.clone(),
            prefixed,
            commit_key,
            cfg_size: CFG_SIZE,
            raw_config: None,
            live_state: DInputState::default(),
            poll_intervals_ms: VecDeque::with_capacity(64),
            hid_log: VecDeque::with_capacity(64),
            last_dinput_report: None,
            disconnected: false,
            shared_js,
            js_stop,
            js_thread,
        };

        if best.has_config_channel {
            conn.query_versions();
        }
        Some(conn)
    }

    pub fn is_disconnected(&self) -> bool {
        self.disconnected
    }

    /// Check whether the underlying `/dev/hidraw*` node still exists (for hot-unplug detection).
    pub fn check_device_present(&mut self) -> bool {
        if self.disconnected {
            return false;
        }
        if self.info.device_path.starts_with("/dev/") && !Path::new(&self.info.device_path).exists()
        {
            self.disconnected = true;
            return false;
        }
        true
    }

    fn drain_hidraw(&mut self) {
        let Some(ref mut f) = self.hidraw else { return };
        let mut buf = [0u8; REPORT_SIZE];
        loop {
            let mut pfd = libc::pollfd {
                fd: f.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            let rc = unsafe { libc::poll(&mut pfd, 1, 5) };
            if rc <= 0 || (pfd.revents & libc::POLLIN) == 0 {
                break;
            }
            if f.read(&mut buf).unwrap_or(0) == 0 {
                break;
            }
        }
    }

    pub fn clear_hid_log(&mut self) {
        self.hid_log.clear();
    }

    fn log_hid_packet(&mut self, dir: &str, bytes: &[u8]) {
        if self.hid_log.len() >= 64 {
            self.hid_log.pop_front();
        }
        let preview_len = bytes.len().min(16);
        let hex: String = bytes[..preview_len]
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(" ");
        let suffix = if bytes.len() > preview_len { " .." } else { "" };
        self.hid_log
            .push_back(format!("{dir} [{:02}B] {hex}{suffix}", bytes.len()));
    }

    fn write_report(&mut self, pkt: &[u8]) -> io::Result<()> {
        let Some(ref mut f) = self.hidraw else {
            return Err(io::Error::new(io::ErrorKind::NotConnected, "not connected"));
        };
        let mut buf = [0u8; REPORT_SIZE];
        let n = pkt.len().min(REPORT_SIZE);
        buf[..n].copy_from_slice(&pkt[..n]);
        if let Err(e) = f.write_all(&buf) {
            if matches!(
                e.raw_os_error(),
                Some(libc::ENODEV) | Some(libc::EIO) | Some(libc::EBADF)
            ) {
                self.disconnected = true;
            }
            return Err(e);
        }
        self.log_hid_packet("TX", &buf[..n]);
        Ok(())
    }

    fn read_report(&mut self, timeout_ms: i32) -> Option<[u8; REPORT_SIZE]> {
        let f = self.hidraw.as_mut()?;
        let mut pfd = libc::pollfd {
            fd: f.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let rc = unsafe { libc::poll(&mut pfd, 1, timeout_ms) };
        if (pfd.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL)) != 0 {
            self.disconnected = true;
            return None;
        }
        if rc <= 0 || (pfd.revents & libc::POLLIN) == 0 {
            return None;
        }
        let mut buf = [0u8; REPORT_SIZE];
        match f.read(&mut buf) {
            Ok(n) if n > 0 => {
                self.log_hid_packet("RX", &buf[..n]);
                Some(buf)
            }
            Err(ref e)
                if matches!(
                    e.raw_os_error(),
                    Some(libc::ENODEV) | Some(libc::EIO) | Some(libc::EBADF)
                ) =>
            {
                self.disconnected = true;
                None
            }
            _ => None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn request(
        &mut self,
        cmd: u16,
        sub: u16,
        data: &[u8],
        total: u32,
        offset: u32,
        len: Option<u16>,
        timeout_ms: i32,
    ) -> Option<Vec<u8>> {
        let check_offset =
            cmd == CMD_READ || cmd == CMD_WRITE || cmd == CMD_MACRO_READ || cmd == CMD_MACRO_WRITE;
        let prefixed = self.prefixed;
        for _attempt in 0..3 {
            self.drain_hidraw();
            let pkt = build_request(cmd, sub, data, total, offset, len, true, prefixed);
            if self.write_report(&pkt).is_err() {
                continue;
            }
            let deadline = Instant::now() + Duration::from_millis(timeout_ms as u64);
            while Instant::now() < deadline {
                let rem = deadline
                    .saturating_duration_since(Instant::now())
                    .as_millis() as i32;
                let Some(report) = self.read_report(rem.clamp(5, 50)) else {
                    if self.disconnected {
                        return None;
                    }
                    continue;
                };
                if let Some((_n, slice)) = parse_reply(&report, cmd) {
                    if check_offset && report.len() >= 18 {
                        let rx_off =
                            u32::from_le_bytes([report[14], report[15], report[16], report[17]]);
                        if rx_off != offset {
                            continue;
                        }
                    }
                    return Some(slice.to_vec());
                }
            }
        }
        None
    }

    /// Query live battery percentage via vendor `CMD_LIVE` (`0x0003`, 24-byte telemetry payload).
    /// Works on Ultimate 2 USB and 2.4GHz XInput (`2dc8:310b`, `0x600F`/`0x6011`) where `QUERY_PAD` is unsupported.
    pub fn refresh_battery(&mut self) -> Option<u8> {
        if self.info.can_write_config {
            if let Some(live) = self.request(CMD_LIVE, 0, &[], 0, 0, None, 250) {
                if live.len() >= 24 {
                    let pct = live[23] & 0x7F;
                    if pct <= 100 {
                        self.info.battery = Some(pct);
                        return Some(pct);
                    }
                }
            }
        }
        if let Some(cap) = read_sysfs_battery_for_8bitdo() {
            self.info.battery = Some(cap);
            return Some(cap);
        }
        self.info.battery
    }

    pub fn query_versions(&mut self) {
        if let Some(info_data) = self.request(CMD_INFO, 0, &[], 0, 0, None, 400) {
            if info_data.len() >= 2 {
                let fw = u16::from_le_bytes([info_data[0], info_data[1]]);
                let fw_str = format!("{:.2}", fw as f32 / 100.0);
                if self.info.transport == Transport::Dongle24G {
                    self.info.dongle_firmware = Some(fw_str);
                } else {
                    self.info.firmware = fw_str;
                }
            }
            if info_data.len() >= 6 {
                let model_id = u16::from_le_bytes([info_data[4], info_data[5]]);
                if matches!(model_id, MODEL_U2_BT_WIRED | MODEL_U2_BT_DONGLE) {
                    self.cfg_size = CFG_SIZE_U2_BT;
                    if model_id == MODEL_U2_BT_DONGLE {
                        self.info.transport = Transport::Dongle24G;
                        self.info.model_name = "8BitDo Ultimate 2 Bluetooth (2.4GHz)".to_string();
                    } else {
                        self.info.model_name = "8BitDo Ultimate 2 Bluetooth (USB)".to_string();
                    }
                }
            }
        }
        self.drain_hidraw();
        if self.write_report(QUERY_VERSION).is_ok() {
            if let Some(r) = self.read_report(200) {
                if r.starts_with(ANSWER_VERSION) && r.len() >= 7 {
                    let fw = u16::from_le_bytes([r[2], r[3]]);
                    self.info.firmware = format!("{:.2}", fw as f32 / 100.0);
                    self.info.edition = r[6];
                }
            }
        }
        self.drain_hidraw();
        if (self.info.pid == PID_U2_DONGLE || self.info.transport == Transport::Dongle24G)
            && self.write_report(QUERY_PAD).is_ok()
        {
            if let Some(r) = self.read_report(250) {
                if r.starts_with(ANSWER_PAD) && r.len() >= 24 {
                    if r[18] <= 100 {
                        self.info.battery = Some(r[18]);
                    }
                    let fw = u16::from_le_bytes([r[19], r[20]]);
                    if fw > 0 {
                        self.info.firmware = format!("{:.2}", fw as f32 / 100.0);
                    }
                    self.info.edition = r[23];
                }
            }
        }
        if self.info.battery.is_none() {
            let _ = self.refresh_battery();
        }
    }

    pub fn read_config(&mut self) -> Option<Vec<u8>> {
        if !self.info.can_write_config {
            return None;
        }
        let cfg_size = self.cfg_size;
        let mut buf = vec![0u8; cfg_size];
        let mut offset = 0usize;
        while offset < cfg_size {
            let chunk = (cfg_size - offset).min(CHUNK);
            let data = self.request(
                CMD_READ,
                0,
                &[],
                cfg_size as u32,
                offset as u32,
                Some(chunk as u16),
                600,
            )?;
            let take = data.len().min(chunk);
            buf[offset..offset + take].copy_from_slice(&data[..take]);
            offset += chunk;
        }
        self.raw_config = Some(buf.clone());
        Some(buf)
    }

    pub fn write_config(&mut self, cfg: &[u8]) -> io::Result<()> {
        if !self.info.can_write_config {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "Config channel not available on this connection mode",
            ));
        }
        let cfg_size = cfg.len();
        let _ = self.request(CMD_REPORT, 0, &[], 0, 0, None, 300);
        let mut offset = 0usize;
        while offset < cfg_size {
            let chunk = (cfg_size - offset).min(CHUNK);
            let res = self.request(
                CMD_WRITE,
                0,
                &cfg[offset..offset + chunk],
                cfg_size as u32,
                offset as u32,
                Some(chunk as u16),
                800,
            );
            if res.is_none() {
                let _ = self.request(CMD_REPORT, 1, &[], 0, 0, None, 300);
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "Write timed out on controller endpoint",
                ));
            }
            offset += chunk;
        }
        let key = self.commit_key;
        let _ = self.request(CMD_COMMIT, key, &[], 0, 0, None, 3000);
        let _ = self.request(CMD_REPORT, 1, &[], 0, 0, None, 300);
        self.raw_config = Some(cfg.to_vec());
        Ok(())
    }

    pub fn write_slice(&mut self, offset: usize, data: &[u8]) -> io::Result<()> {
        if !self.info.can_write_config {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "Config channel not available on this connection mode",
            ));
        }
        let cfg_size = self.cfg_size;
        let mut pos = 0usize;
        while pos < data.len() {
            let chunk = (data.len() - pos).min(CHUNK);
            let res = self.request(
                CMD_WRITE,
                0,
                &data[pos..pos + chunk],
                cfg_size as u32,
                (offset + pos) as u32,
                Some(chunk as u16),
                800,
            );
            if res.is_none() {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "Partial write timed out on controller endpoint",
                ));
            }
            pos += chunk;
        }
        // Keep local raw_config cache synchronized with partial hardware writes.
        if let Some(ref mut raw) = self.raw_config {
            if offset + data.len() <= raw.len() {
                raw[offset..offset + data.len()].copy_from_slice(data);
            }
        }
        Ok(())
    }

    /// Recomputes and writes the 4-byte CRC-16/MODBUS at offset 12 if `raw_config` is cached.
    fn sync_cached_crc(&mut self) {
        if let Some(mut raw) = self.raw_config.clone() {
            if raw.len() > 16 {
                let crc = crc16_modbus(&raw[16..]) as u32;
                let crc_bytes = crc.to_le_bytes();
                raw[12..16].copy_from_slice(&crc_bytes);
                self.raw_config = Some(raw);
                let _ = self.write_slice(12, &crc_bytes);
            }
        }
    }

    /// Read raw macro steps from flash via `CMD_MACRO_READ`.
    pub fn read_macro_steps(&mut self, offset: u16, count: u16) -> Vec<MacroStep> {
        if !self.info.can_write_config || count == 0 {
            return Vec::new();
        }
        let total_bytes = ((count as usize) * 10).min(MACRO_AREA);
        let mut raw = vec![0u8; total_bytes];
        let mut pos = 0usize;
        while pos < total_bytes {
            let chunk = (total_bytes - pos).min(MACRO_CHUNK);
            let Some(data) = self.request(
                CMD_MACRO_READ,
                0,
                &[],
                total_bytes as u32,
                (offset as usize + pos) as u32,
                Some(chunk as u16),
                500,
            ) else {
                break;
            };
            let take = data.len().min(chunk);
            raw[pos..pos + take].copy_from_slice(&data[..take]);
            pos += chunk;
        }
        decode_macro_steps(&raw, count as usize)
    }

    /// Erase and write macro steps to flash via `CMD_MACRO_ERASE` + `CMD_MACRO_WRITE`.
    pub fn write_macro_steps(&mut self, offset: u16, steps: &[MacroStep]) -> io::Result<()> {
        if !self.info.can_write_config {
            return Ok(());
        }
        let _ = self.request(
            CMD_MACRO_ERASE,
            0,
            &[],
            MACRO_AREA as u32,
            offset as u32,
            None,
            1200,
        );
        if steps.is_empty() {
            return Ok(());
        }
        let payload = encode_macro_steps(steps);
        let total = payload.len() as u32;
        let mut pos = 0usize;
        while pos < payload.len() {
            let chunk = (payload.len() - pos).min(MACRO_CHUNK);
            let res = self.request(
                CMD_MACRO_WRITE,
                0,
                &payload[pos..pos + chunk],
                total,
                (offset as usize + pos) as u32,
                Some(chunk as u16),
                800,
            );
            if res.is_none() {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "Macro flash write timed out",
                ));
            }
            pos += chunk;
        }
        Ok(())
    }

    /// Load macro step payloads for all non-empty macros across all 3 profile slots.
    pub fn load_all_macros(&mut self, cfg: &mut ConfigRecord) {
        if !self.info.can_write_config {
            return;
        }
        for slot in &mut cfg.slots {
            for mac in &mut slot.macros {
                if mac.max_steps > 0 {
                    mac.steps = self.read_macro_steps(mac.offset, mac.max_steps);
                }
            }
        }
    }

    /// Write macro step payloads for a single profile slot to controller macro flash,
    /// leaving sibling slots' macro flash regions untouched.
    pub fn save_slot_macros(&mut self, slot: &ProfileSlot) -> io::Result<()> {
        if !self.info.can_write_config {
            return Ok(());
        }
        for mac in &slot.macros {
            if !mac.steps.is_empty() || mac.max_steps > 0 {
                self.write_macro_steps(mac.offset, &mac.steps)?;
            }
        }
        Ok(())
    }

    /// Write macro step payloads for all slots to controller macro flash.
    pub fn save_all_macros(&mut self, cfg: &ConfigRecord) -> io::Result<()> {
        if !self.info.can_write_config {
            return Ok(());
        }
        for slot in &cfg.slots {
            self.save_slot_macros(slot)?;
        }
        Ok(())
    }

    /// Immediately switch the physical controller to the given profile slot (0..2),
    /// ensuring the slot flag is enabled and committing `cur_slot` to flash.
    pub fn switch_profile(&mut self, slot: usize) -> io::Result<()> {
        if !self.info.can_write_config {
            return Ok(());
        }
        let s = slot.min(2);
        let _ = self.request(CMD_REPORT, 0, &[], 0, 0, None, 300);

        let flag = 0x2020_0911u32.to_le_bytes();
        let _ = self.write_slice(4 * s, &flag);

        let cur = (s as u16).to_le_bytes();
        let res = self.write_slice(18, &cur);
        self.sync_cached_crc();

        let key = self.commit_key;
        let _ = self.request(CMD_COMMIT, key, &[], 0, 0, None, 2500);
        let _ = self.request(CMD_REPORT, 1, &[], 0, 0, None, 300);
        res
    }

    /// Immediately apply the active slot's button mapping to the controller hardware.
    pub fn apply_mapping_config(
        &mut self,
        slot: usize,
        mappings: &[u32; 22],
    ) -> io::Result<()> {
        if !self.info.can_write_config {
            return Ok(());
        }
        let s = slot.min(2);
        let _ = self.request(CMD_REPORT, 0, &[], 0, 0, None, 300);

        // Ensure slot flag is enabled and active cur_slot points to this slot
        let flag = 0x2020_0911u32.to_le_bytes();
        let _ = self.write_slice(4 * s, &flag);
        let cur = (s as u16).to_le_bytes();
        let _ = self.write_slice(18, &cur);

        // Write mapping section (92 bytes at 224 + 92 * s)
        let mut buf = [0u8; 92];
        buf[0..4].copy_from_slice(&flag);
        for (i, &code) in mappings.iter().enumerate() {
            let off = 4 + 4 * i;
            buf[off..off + 4].copy_from_slice(&code.to_le_bytes());
        }
        let res = self.write_slice(224 + 92 * s, &buf);
        self.sync_cached_crc();

        let key = self.commit_key;
        let _ = self.request(CMD_COMMIT, key, &[], 0, 0, None, 2500);
        let _ = self.request(CMD_REPORT, 1, &[], 0, 0, None, 300);
        res
    }

    /// Immediately apply the active slot's LED configuration to the hardware controller.
    #[allow(clippy::too_many_arguments)]
    pub fn apply_led_config(
        &mut self,
        slot: usize,
        theme: LedTheme,
        dynamic_color: u32,
        dynamic_bg: u32,
        hotwheel_color: u32,
        hotwheel_bg: u32,
        speed: u8,
        custom: &[u32; 24],
    ) -> io::Result<()> {
        if !self.info.can_write_config {
            return Ok(());
        }
        if theme == LedTheme::Off {
            return self.set_led_theme(LedTheme::Off);
        }
        let s = slot.min(2);
        let _ = self.request(CMD_REPORT, 0, &[], 0, 0, None, 300);

        // Ensure slot flag is enabled and active cur_slot points to this slot,
        // otherwise the controller ignores per-slot LED colors when no custom slot is active.
        let flag = 0x2020_0911u32.to_le_bytes();
        let _ = self.write_slice(4 * s, &flag);
        let cur = (s as u16).to_le_bytes();
        let _ = self.write_slice(18, &cur);

        let (ld_base, lh_base, lc_base) = led_section_offsets(self.cfg_size);
        let res = match theme {
            LedTheme::Dynamic => {
                let mut buf = [0u8; 12];
                buf[0..4].copy_from_slice(&flag);
                buf[4..8].copy_from_slice(&(dynamic_color & 0x00FF_FFFF).to_le_bytes());
                buf[8..12].copy_from_slice(&(dynamic_bg & 0x00FF_FFFF).to_le_bytes());
                self.write_slice(ld_base + 12 * s, &buf)
            }
            LedTheme::Hotwheel => {
                let mut buf = [0u8; 16];
                buf[0..4].copy_from_slice(&flag);
                buf[4..8].copy_from_slice(&(hotwheel_color & 0x00FF_FFFF).to_le_bytes());
                buf[8..12].copy_from_slice(&(hotwheel_bg & 0x00FF_FFFF).to_le_bytes());
                buf[12] = speed.clamp(1, 15);
                self.write_slice(lh_base + 16 * s, &buf)
            }
            LedTheme::Custom => {
                let mut buf = [0u8; 100];
                buf[0..4].copy_from_slice(&flag);
                for (i, &c) in custom.iter().enumerate() {
                    let off = 4 + 4 * i;
                    buf[off..off + 4].copy_from_slice(&(c & 0x00FF_FFFF).to_le_bytes());
                }
                self.write_slice(lc_base + 100 * s, &buf)
            }
            LedTheme::Off => Ok(()),
        };
        self.sync_cached_crc();

        let key = self.commit_key;
        let _ = self.request(CMD_COMMIT, key, &[], 0, 0, None, 2500);
        let _ = self.request(CMD_SET_THEME, theme as u16, &[], 0, 0, None, 400);
        let _ = self.request(CMD_REPORT, 1, &[], 0, 0, None, 300);
        res
    }

    pub fn set_led_theme(&mut self, theme: LedTheme) -> io::Result<()> {
        if !self.info.can_write_config {
            return Ok(());
        }
        let _ = self.request(CMD_SET_THEME, theme as u16, &[], 0, 0, None, 400);
        Ok(())
    }

    pub fn get_led_theme(&mut self) -> Option<LedTheme> {
        if !self.info.can_write_config {
            return None;
        }
        let d = self.request(CMD_GET_THEME, 0, &[], 0, 0, None, 400)?;
        d.first().copied().map(LedTheme::from_u8)
    }

    /// Trigger a short haptic rumble test pulse via Linux `evdev` `FF_RUMBLE`.
    pub fn test_rumble(&self, left_pct: u8, right_pct: u8, duration_ms: u16) -> io::Result<()> {
        let Some(ref ev_path) = self.event_path else {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "No /dev/input/event* force-feedback node found",
            ));
        };
        let path = ev_path.clone();
        let strong = ((left_pct.min(100) as u32 * 0xFFFF) / 100) as u16;
        let weak = ((right_pct.min(100) as u32 * 0xFFFF) / 100) as u16;

        // Verify we can open it synchronously so errors surface immediately to UI.
        let mut f = OpenOptions::new().read(true).write(true).open(&path)?;

        #[repr(C)]
        struct FfEffect {
            type_: u16,
            id: i16,
            direction: u16,
            trigger_button: u16,
            trigger_interval: u16,
            replay_length: u16,
            replay_delay: u16,
            _pad: u16,
            strong_magnitude: u16,
            weak_magnitude: u16,
            _rest: [u8; 28],
        }

        #[repr(C)]
        struct InputEvent {
            tv_sec: libc::c_long,
            tv_usec: libc::c_long,
            type_: u16,
            code: u16,
            value: i32,
        }

        const FF_RUMBLE: u16 = 0x50;
        const EV_FF: u16 = 0x15;
        const EVIOCSFF: libc::c_ulong = 0x4030_4580;
        const EVIOCRMFF: libc::c_ulong = 0x4004_4581;

        let mut effect = FfEffect {
            type_: FF_RUMBLE,
            id: -1,
            direction: 0,
            trigger_button: 0,
            trigger_interval: 0,
            replay_length: duration_ms.clamp(50, 2000),
            replay_delay: 0,
            _pad: 0,
            strong_magnitude: strong,
            weak_magnitude: weak,
            _rest: [0u8; 28],
        };

        let rc = unsafe { libc::ioctl(f.as_raw_fd(), EVIOCSFF as _, &mut effect) };
        if rc < 0 {
            return Err(io::Error::last_os_error());
        }
        let effect_id = effect.id;

        let play = InputEvent {
            tv_sec: 0,
            tv_usec: 0,
            type_: EV_FF,
            code: effect_id as u16,
            value: 1,
        };
        let bytes = unsafe {
            std::slice::from_raw_parts(
                (&play as *const InputEvent) as *const u8,
                std::mem::size_of::<InputEvent>(),
            )
        };
        f.write_all(bytes)?;

        // Keep fd open and clean up the uploaded effect after playback completes.
        let wait_ms = duration_ms.clamp(50, 2000) as u64 + 60;
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(wait_ms));
            unsafe {
                libc::ioctl(f.as_raw_fd(), EVIOCRMFF as _, effect_id as libc::c_int);
            }
        });
        Ok(())
    }

    /// Non-blocking poll for live controller input from the background `/dev/input/js*` reader
    /// or `/dev/hidraw*` (DInput/Bluetooth). Returns `true` if state changed.
    pub fn poll_live_input(&mut self) -> bool {
        let mut changed = false;

        // 1. Pull latest state + microsecond-accurate polling intervals from background js thread.
        if let Some(ref shared) = self.shared_js {
            if let Ok(mut guard) = shared.lock() {
                if guard.disconnected {
                    self.disconnected = true;
                }
                if guard.dirty {
                    self.live_state = guard.state.clone();
                    self.poll_intervals_ms = guard.poll_intervals_ms.clone();
                    guard.dirty = false;
                    changed = true;
                }
            }
        }

        // 2. Fallback: passive DInput hidraw reports (Bluetooth / 2dc8:6012).
        if !self.info.can_write_config {
            if let Some(report) = self.read_report(0) {
                if let Some(state) = parse_dinput(&report) {
                    let now = Instant::now();
                    if let Some(prev) = self.last_dinput_report {
                        let dt = now.duration_since(prev).as_secs_f32() * 1000.0;
                        if (0.2..200.0).contains(&dt) {
                            if self.poll_intervals_ms.len() >= 64 {
                                self.poll_intervals_ms.pop_front();
                            }
                            self.poll_intervals_ms.push_back(dt);
                        }
                    }
                    self.last_dinput_report = Some(now);

                    if let Some(b) = state.battery {
                        self.info.battery = Some(b);
                    }
                    if self.live_state != state {
                        self.live_state = state;
                        changed = true;
                    }
                }
            }
        }

        changed
    }
}
