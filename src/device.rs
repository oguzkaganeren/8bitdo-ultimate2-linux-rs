//! Device discovery, auto-connect, and direct Linux `/dev/hidraw` + `/dev/input` I/O.
//!
//! No udev rules script is ever required or installed by this application:
//! on startup and continuously in the background, we scan `/sys/class/hidraw` for
//! USB (`2dc8:310b`), 2.4GHz dongle (`2dc8:6013`), and Bluetooth / DInput
//! (`2dc8:6012`, `2dc8:3106`, `2dc8:6007`, `2dc8:3012`, `2dc8:3013`) controllers,
//! automatically opening accessible nodes directly.

#![allow(dead_code)]

use crate::protocol::{
    build_request, parse_dinput, parse_reply, DInputState, LedTheme, ANSWER_PAD, ANSWER_VERSION,
    CFG_SIZE, CHUNK, CMD_COMMIT, CMD_GET_THEME, CMD_INFO, CMD_READ, CMD_REPORT, CMD_SET_THEME,
    CMD_WRITE, COMMIT_KEY, PID_24G, PID_24G_DONGLE, PID_24G_IDLE, PID_BT_CONFIG, PID_BT_XINPUT,
    PID_U2_DINPUT, PID_U2_DONGLE, PID_U2_USB_XINPUT, QUERY_PAD, QUERY_VERSION, REPORT_SIZE, VID,
};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};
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
            battery: Some(88),
            transport: Transport::Demo,
            model_name: "8BitDo Ultimate 2 Wireless".to_string(),
            device_path: "No controller connected (preview)".to_string(),
            pid: PID_U2_DINPUT,
            can_write_config: false,
            permission_note: None,
        }
    }
}

fn read_bytes(path: impl AsRef<Path>) -> Vec<u8> {
    fs::read(path).unwrap_or_default()
}

fn read_string(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

fn find_input_node(usb_dir: &Path) -> Option<PathBuf> {
    let usb_canon = fs::canonicalize(usb_dir).ok()?;
    for prefix in ["js", "event"] {
        let Ok(entries) = fs::read_dir("/sys/class/input") else {
            continue;
        };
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
        let js_path = usb_dir.as_deref().and_then(find_input_node);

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

        let permission_denied = match OpenOptions::new().read(true).write(has_config_channel).open(&hidraw_path) {
            Ok(_) => false,
            Err(e) => e.kind() == io::ErrorKind::PermissionDenied,
        };

        found.push(DiscoveredDevice {
            hidraw_path,
            js_path,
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
    keepalive: Option<File>,
    pub raw_config: Option<[u8; CFG_SIZE]>,
    pub live_state: DInputState,
}

impl ControllerConnection {
    /// Attempt to automatically open the best discovered controller.
    pub fn auto_connect() -> Option<Self> {
        let devices = discover_devices();
        let best = devices.into_iter().next()?;

        if best.permission_denied {
            return Some(Self {
                info: DeviceInfo {
                    firmware: "—".to_string(),
                    dongle_firmware: None,
                    edition: 0,
                    battery: None,
                    transport: best.transport,
                    model_name: best.name,
                    device_path: best.hidraw_path.display().to_string(),
                    pid: best.pid,
                    can_write_config: false,
                    permission_note: Some(format!(
                        "Device detected at {}, but current user cannot open it yet (no read/write permission).",
                        best.hidraw_path.display()
                    )),
                },
                hidraw: None,
                keepalive: None,
                raw_config: None,
                live_state: DInputState::default(),
            });
        }

        let file = OpenOptions::new()
            .read(true)
            .write(best.has_config_channel)
            .custom_flags(libc::O_NONBLOCK)
            .open(&best.hidraw_path)
            .ok()?;

        // Keep XInput/joystick node open so firmware services config requests without stalling.
        let keepalive = best.js_path.as_ref().and_then(|p| {
            OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NONBLOCK)
                .open(p)
                .ok()
        });

        let mut conn = Self {
            info: DeviceInfo {
                firmware: "1.10".to_string(),
                dongle_firmware: if best.transport == Transport::Dongle24G {
                    Some("1.06".to_string())
                } else {
                    None
                },
                edition: 0,
                battery: None,
                transport: best.transport,
                model_name: best.name,
                device_path: best.hidraw_path.display().to_string(),
                pid: best.pid,
                can_write_config: best.has_config_channel,
                permission_note: None,
            },
            hidraw: Some(file),
            keepalive,
            raw_config: None,
            live_state: DInputState::default(),
        };

        if best.has_config_channel {
            conn.query_versions();
        }
        Some(conn)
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

    fn drain_keepalive(&mut self) {
        if let Some(ref mut js) = self.keepalive {
            let mut buf = [0u8; 64];
            for _ in 0..16 {
                if js.read(&mut buf).is_err() {
                    break;
                }
            }
        }
    }

    fn write_report(&mut self, pkt: &[u8]) -> io::Result<()> {
        let Some(ref mut f) = self.hidraw else {
            return Err(io::Error::new(io::ErrorKind::NotConnected, "not connected"));
        };
        let mut buf = [0u8; REPORT_SIZE];
        let n = pkt.len().min(REPORT_SIZE);
        buf[..n].copy_from_slice(&pkt[..n]);
        f.write_all(&buf)?;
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
        if rc <= 0 || (pfd.revents & libc::POLLIN) == 0 {
            return None;
        }
        let mut buf = [0u8; REPORT_SIZE];
        match f.read(&mut buf) {
            Ok(n) if n > 0 => Some(buf),
            _ => None,
        }
    }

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
        let check_offset = cmd == CMD_READ || cmd == CMD_WRITE;
        for _attempt in 0..3 {
            self.drain_keepalive();
            self.drain_hidraw();
            let pkt = build_request(cmd, sub, data, total, offset, len, true, false);
            if self.write_report(&pkt).is_err() {
                continue;
            }
            let deadline = Instant::now() + Duration::from_millis(timeout_ms as u64);
            while Instant::now() < deadline {
                self.drain_keepalive();
                let rem = deadline
                    .saturating_duration_since(Instant::now())
                    .as_millis() as i32;
                let Some(report) = self.read_report(rem.clamp(5, 50)) else {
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
        if self.info.pid == PID_U2_DONGLE && self.write_report(QUERY_PAD).is_ok() {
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
    }

    pub fn read_config(&mut self) -> Option<[u8; CFG_SIZE]> {
        if !self.info.can_write_config {
            return None;
        }
        let mut buf = [0u8; CFG_SIZE];
        let mut offset = 0usize;
        while offset < CFG_SIZE {
            let chunk = (CFG_SIZE - offset).min(CHUNK);
            let data = self.request(
                CMD_READ,
                0,
                &[],
                CFG_SIZE as u32,
                offset as u32,
                Some(chunk as u16),
                600,
            )?;
            let take = data.len().min(chunk);
            buf[offset..offset + take].copy_from_slice(&data[..take]);
            offset += chunk;
        }
        self.raw_config = Some(buf);
        Some(buf)
    }

    pub fn write_config(&mut self, cfg: &[u8; CFG_SIZE]) -> io::Result<()> {
        if !self.info.can_write_config {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "Config channel not available on this connection mode",
            ));
        }
        let _ = self.request(CMD_REPORT, 0, &[], 0, 0, None, 300);
        let mut offset = 0usize;
        while offset < CFG_SIZE {
            let chunk = (CFG_SIZE - offset).min(CHUNK);
            let res = self.request(
                CMD_WRITE,
                0,
                &cfg[offset..offset + chunk],
                CFG_SIZE as u32,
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
        let _ = self.request(CMD_COMMIT, COMMIT_KEY, &[], 0, 0, None, 3000);
        let _ = self.request(CMD_REPORT, 1, &[], 0, 0, None, 300);
        self.raw_config = Some(*cfg);
        Ok(())
    }

    pub fn write_slice(&mut self, offset: usize, data: &[u8]) -> io::Result<()> {
        if !self.info.can_write_config {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "Config channel not available on this connection mode",
            ));
        }
        let mut pos = 0usize;
        while pos < data.len() {
            let chunk = (data.len() - pos).min(CHUNK);
            let res = self.request(
                CMD_WRITE,
                0,
                &data[pos..pos + chunk],
                CFG_SIZE as u32,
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

        let _ = self.request(CMD_COMMIT, COMMIT_KEY, &[], 0, 0, None, 2500);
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

        let _ = self.request(CMD_COMMIT, COMMIT_KEY, &[], 0, 0, None, 2500);
        let _ = self.request(CMD_REPORT, 1, &[], 0, 0, None, 300);
        res
    }

    /// Immediately apply the active slot's LED configuration to the hardware controller.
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
        let s = slot.min(2);
        let _ = self.request(CMD_REPORT, 0, &[], 0, 0, None, 300);

        let res = match theme {
            LedTheme::Dynamic => {
                let mut buf = [0u8; 12];
                buf[0..4].copy_from_slice(&0x2020_0911u32.to_le_bytes());
                buf[4..8].copy_from_slice(&(dynamic_color & 0x00FF_FFFF).to_le_bytes());
                buf[8..12].copy_from_slice(&(dynamic_bg & 0x00FF_FFFF).to_le_bytes());
                self.write_slice(1208 + 12 * s, &buf)
            }
            LedTheme::Hotwheel => {
                let mut buf = [0u8; 16];
                buf[0..4].copy_from_slice(&0x2020_0911u32.to_le_bytes());
                buf[4..8].copy_from_slice(&(hotwheel_color & 0x00FF_FFFF).to_le_bytes());
                buf[8..12].copy_from_slice(&(hotwheel_bg & 0x00FF_FFFF).to_le_bytes());
                buf[12] = speed.clamp(1, 15);
                self.write_slice(1244 + 16 * s, &buf)
            }
            LedTheme::Custom => {
                let mut buf = [0u8; 100];
                buf[0..4].copy_from_slice(&0x2020_0911u32.to_le_bytes());
                for (i, &c) in custom.iter().enumerate() {
                    let off = 4 + 4 * i;
                    buf[off..off + 4].copy_from_slice(&(c & 0x00FF_FFFF).to_le_bytes());
                }
                self.write_slice(1292 + 100 * s, &buf)
            }
            LedTheme::Off => Ok(()),
        };

        let _ = self.request(CMD_COMMIT, COMMIT_KEY, &[], 0, 0, None, 2500);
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

    /// Non-blocking poll for live controller input from either `/dev/input/js*` (XInput/USB/2.4G)
    /// or `/dev/hidraw*` (DInput/Bluetooth). Returns `true` if state changed.
    pub fn poll_live_input(&mut self) -> bool {
        let mut changed = false;

        // 1. Poll Linux joystick node (/dev/input/js*) for XInput / USB / 2.4GHz dongle events.
        if let Some(ref mut js) = self.keepalive {
            let mut ev = [0u8; 8];
            const JS_BUTTONS: [&str; 11] = [
                "A", "B", "X", "Y", "LB", "RB", "Select", "Start", "Home", "L3", "R3",
            ];
            for _ in 0..64 {
                match js.read(&mut ev) {
                    Ok(8) => {
                        let value = i16::from_le_bytes([ev[4], ev[5]]);
                        let ev_type = ev[6] & 0x7F;
                        let number = ev[7] as usize;
                        match ev_type {
                            0x01 => {
                                if let Some(&name) = JS_BUTTONS.get(number) {
                                    self.live_state.set_button(name, value != 0);
                                    changed = true;
                                }
                            }
                            0x02 => {
                                let u8_val = (((value as i32) + 32768) >> 8).clamp(0, 255) as u8;
                                match number {
                                    0 => self.live_state.lx = u8_val,
                                    1 => self.live_state.ly = u8_val,
                                    2 => self.live_state.lt = u8_val,
                                    3 => self.live_state.rx = u8_val,
                                    4 => self.live_state.ry = u8_val,
                                    5 => self.live_state.rt = u8_val,
                                    6 => {
                                        self.live_state.hat_x = if value < -10000 {
                                            -1
                                        } else if value > 10000 {
                                            1
                                        } else {
                                            0
                                        };
                                    }
                                    7 => {
                                        self.live_state.hat_y = if value < -10000 {
                                            -1
                                        } else if value > 10000 {
                                            1
                                        } else {
                                            0
                                        };
                                    }
                                    _ => {}
                                }
                                changed = true;
                            }
                            _ => {}
                        }
                    }
                    _ => break,
                }
            }
        }

        // 2. Fallback: passive DInput hidraw reports (Bluetooth / 2dc8:6012).
        if !self.info.can_write_config {
            if let Some(report) = self.read_report(0) {
                if let Some(state) = parse_dinput(&report) {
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
