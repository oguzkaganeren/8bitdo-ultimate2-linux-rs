//! Wire protocol and 1592-byte configuration record for the 8BitDo Ultimate 2 family.
//! Based on the reverse-engineered specification in MiguelSanzBr/8bitdo-ultimate2-linux.

#![allow(dead_code)]

use serde::{Deserialize, Serialize};

pub const VID: u16 = 0x2DC8;
pub const PID_U2_USB_XINPUT: u16 = 0x310B;
pub const PID_U2_DINPUT: u16 = 0x6012;
pub const PID_U2_DONGLE: u16 = 0x6013;
pub const PID_BT_XINPUT: u16 = 0x3106;
pub const PID_BT_CONFIG: u16 = 0x6007;
pub const PID_24G: u16 = 0x3012;
pub const PID_24G_DONGLE: u16 = 0x3013;
pub const PID_24G_IDLE: u16 = 0x3109;

pub const CFG_SIZE: usize = 1592;
pub const CFG_SIZE_BT: usize = 1652;
pub const CFG_SIZE_U2_BT: usize = 2768;
pub const CHUNK: usize = 45;
pub const REPORT_SIZE: usize = 64;

/// Model IDs reported in `CMD_INFO` bytes `4..6` that use the 2768-byte config record.
pub const MODEL_U2_BT_WIRED: u16 = 0x600F;
pub const MODEL_U2_BT_DONGLE: u16 = 0x6011;

/// Returns `(led_dynamic_base, led_hotwheel_base, led_custom_base)` for a given config record size.
pub fn led_section_offsets(cfg_size: usize) -> (usize, usize, usize) {
    if cfg_size >= CFG_SIZE_U2_BT {
        (2384, 2420, 2468)
    } else {
        (1208, 1244, 1292)
    }
}

pub const CMD_WRITE: u16 = 1;
pub const CMD_READ: u16 = 2;
pub const CMD_LIVE: u16 = 3;
pub const CMD_COMMIT: u16 = 6;
pub const CMD_REPORT: u16 = 7;
pub const CMD_SET_THEME: u16 = 0x40;
pub const CMD_GET_THEME: u16 = 0x41;
pub const CMD_INFO: u16 = 0x0100;
pub const CMD_MACRO_READ: u16 = 0x0102;
pub const CMD_MACRO_WRITE: u16 = 0x0103;
pub const CMD_MACRO_ERASE: u16 = 0x0104;
pub const CMD_DONGLE_CONNECTED: u16 = 0x0120;

pub const COMMIT_KEY: u16 = 0x123;
pub const COMMIT_KEY_BT: u16 = 0x15;

pub const MACRO_AREA: usize = 4096;
pub const MACRO_CHUNK: usize = 32;

pub const FLAG_ENABLED: u32 = 0x2020_0911;
pub const FLAG_DISABLED: u32 = 0x2019_0000;

pub const QUERY_VERSION: &[u8] = &[0x81, 0x05, 0x00, 0x21, 0x01];
pub const ANSWER_VERSION: &[u8] = &[0x02, 0x22];
pub const QUERY_PAD: &[u8] = &[0x81, 0x04, 0x21, 0x01, 0x00, 0x00, 0x06];
pub const ANSWER_PAD: &[u8] = &[0x02, 0x04, 0x04, 0x00, 0x21, 0x01];

/// Feature bits in `special_feature` (offset 204 + 8*s).
pub const FEAT_INVERT_LS_X: u32 = 0x0001;
pub const FEAT_INVERT_LS_Y: u32 = 0x0002;
pub const FEAT_INVERT_RS_X: u32 = 0x0004;
pub const FEAT_INVERT_RS_Y: u32 = 0x0008;
pub const FEAT_SWAP_STICKS: u32 = 0x0010;
pub const FEAT_SWAP_TRIGGERS: u32 = 0x0080;
pub const FEAT_SWAP_LS_DPAD: u32 = 0x0100;
pub const FEAT_TRIGGER_RUMBLE: u32 = 0x8000;

/// Physical buttons in `map_key.key[]` order (22 entries for Ultimate 2).
pub const PHYSICAL_BUTTONS: [&str; 22] = [
    "A", "B", "X", "Y", "LB", "RB", "LT", "RT", "L3", "R3", "Select", "Start", "Star", "Home",
    "Up", "Down", "Left", "Right", "P1", "P2", "P3", "P4",
];

/// Output key codes (name, u32 bit/code).
pub const KEYCODE_TABLE: &[(&str, u32)] = &[
    ("None", 0x0000_0000),
    ("A", 0x0000_2000),
    ("B", 0x0000_1000),
    ("X", 0x0000_0010),
    ("Y", 0x0000_0020),
    ("LB", 0x0000_0400),
    ("RB", 0x0000_0800),
    ("LT", 0x0000_4000),
    ("RT", 0x0000_8000),
    ("L3", 0x0000_0002),
    ("R3", 0x0000_0004),
    ("Select", 0x0000_0008),
    ("Start", 0x0000_0001),
    ("Menu", 0x0001_0000),
    ("Home", 0x0002_0000),
    ("Up", 0x0000_0200),
    ("Down", 0x0000_0100),
    ("Left", 0x0000_0080),
    ("Right", 0x0000_0040),
    ("P1 (PR)", 0x0200_0000),
    ("P2 (PL)", 0x0400_0000),
    ("P3 (L4)", 0x0020_0000),
    ("P4 (R4)", 0x4000_0000),
    ("P5", 0x0010_0000),
    ("Screenshot", 0x0040_0000),
    ("Turbo Single", 0x0080_0000),
    ("Turbo Auto", 0x0100_0000),
    ("RS Up", 0x0800_0001),
    ("RS Down", 0x0800_0002),
    ("RS Left", 0x0800_0004),
    ("RS Right", 0x0800_0008),
    ("LS Up", 0x0800_0010),
    ("LS Down", 0x0800_0020),
    ("LS Left", 0x0800_0040),
    ("LS Right", 0x0800_0080),
];

/// Single-bit keys eligible for multi-button combinations (OR'd together).
pub const COMBO_BITS: &[(&str, u32)] = &[
    ("A", 0x2000),
    ("B", 0x1000),
    ("X", 0x0010),
    ("Y", 0x0020),
    ("LB", 0x0400),
    ("RB", 0x0800),
    ("LT", 0x4000),
    ("RT", 0x8000),
    ("L3", 0x0002),
    ("R3", 0x0004),
    ("Select", 0x0008),
    ("Start", 0x0001),
    ("Up", 0x0200),
    ("Down", 0x0100),
    ("Left", 0x0080),
    ("Right", 0x0040),
];

/// Active LED theme (global, not per slot).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LedTheme {
    /// Theme 2: Dynamic (Fire Ring)
    Dynamic = 2,
    /// Theme 3: Hotwheel (Tracing RGB)
    Hotwheel = 3,
    /// Theme 4: Custom (24 individual LEDs)
    Custom = 4,
    /// Theme 5: Off
    Off = 5,
}

impl LedTheme {
    pub fn from_u8(v: u8) -> Self {
        match v {
            2 => Self::Dynamic,
            3 => Self::Hotwheel,
            4 => Self::Custom,
            5 => Self::Off,
            _ => Self::Dynamic,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Dynamic => "Fire Ring",
            Self::Hotwheel => "Tracing RGB",
            Self::Custom => "Custom",
            Self::Off => "Off",
        }
    }
}

/// CRC-16/MODBUS (reflected polynomial 0xA001, init 0xFFFF).
pub fn crc16_modbus(data: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &byte in data {
        let mut b = byte as u16;
        for _ in 0..8 {
            if (crc ^ b) & 1 != 0 {
                crc = (crc >> 1) ^ 0xA001;
            } else {
                crc >>= 1;
            }
            b >>= 1;
        }
    }
    crc
}

/// Build a 64-byte vendor HID request frame.
#[allow(clippy::too_many_arguments)]
pub fn build_request(
    cmd: u16,
    sub: u16,
    data: &[u8],
    total: u32,
    offset: u32,
    length: Option<u16>,
    with_crc: bool,
    prefixed: bool,
) -> [u8; REPORT_SIZE] {
    let len = length.unwrap_or(data.len() as u16) as usize;
    let mut payload = vec![0u8; len];
    let copy_len = data.len().min(len);
    payload[..copy_len].copy_from_slice(&data[..copy_len]);
    let crc = if with_crc && len > 0 {
        crc16_modbus(&payload)
    } else {
        0
    };

    let mut body = Vec::with_capacity(1 + 16 + len);
    body.push(0x04);
    body.extend_from_slice(&cmd.to_le_bytes());
    body.extend_from_slice(&sub.to_le_bytes());
    body.extend_from_slice(&(len as u16).to_le_bytes());
    body.extend_from_slice(&crc.to_le_bytes());
    body.extend_from_slice(&total.to_le_bytes());
    body.extend_from_slice(&offset.to_le_bytes());
    body.extend_from_slice(&payload);

    let mut pkt = [0u8; REPORT_SIZE];
    pkt[0] = 0x81;
    let mut idx = 1;
    if prefixed {
        pkt[idx] = body.len() as u8;
        idx += 1;
    }
    let avail = (REPORT_SIZE - idx).min(body.len());
    pkt[idx..idx + avail].copy_from_slice(&body[..avail]);
    pkt
}

/// Parse a `02 04` reply frame matching `cmd`. Returns `(len, data_slice)`.
pub fn parse_reply(report: &[u8], cmd: u16) -> Option<(usize, &[u8])> {
    if report.len() < 18 || report[0] != 0x02 || report[1] != 0x04 {
        return None;
    }
    let tag = u16::from_le_bytes([report[2], report[3]]);
    let reply_cmd = u16::from_le_bytes([report[4], report[5]]);
    if tag != 4 || reply_cmd != cmd {
        return None;
    }
    let n = u16::from_le_bytes([report[6], report[7]]) as usize;
    let end = (18 + n).min(report.len());
    Some((n, &report[18..end]))
}

/// Parsed live controller state (from DInput `2dc8:6012` OR Linux `/dev/input/js*`).
#[derive(Debug, Clone, PartialEq)]
pub struct DInputState {
    pub buttons: Vec<String>,
    pub lx: u8,
    pub ly: u8,
    pub rx: u8,
    pub ry: u8,
    pub rt: u8,
    pub lt: u8,
    pub hat_x: i8,
    pub hat_y: i8,
    pub battery: Option<u8>,
    /// Optional 6-axis IMU sample `[gx, gy, gz (deg/s), ax, ay, az (g)]` from 34-byte DInput reports.
    pub imu: Option<[f32; 6]>,
}

impl Default for DInputState {
    fn default() -> Self {
        Self {
            buttons: Vec::new(),
            lx: 128,
            ly: 128,
            rx: 128,
            ry: 128,
            rt: 0,
            lt: 0,
            hat_x: 0,
            hat_y: 0,
            battery: None,
            imu: None,
        }
    }
}

impl DInputState {
    pub fn is_pressed(&self, name: &str) -> bool {
        match name {
            "Up" => self.hat_y < 0 || self.buttons.iter().any(|b| b == "Up"),
            "Down" => self.hat_y > 0 || self.buttons.iter().any(|b| b == "Down"),
            "Left" => self.hat_x < 0 || self.buttons.iter().any(|b| b == "Left"),
            "Right" => self.hat_x > 0 || self.buttons.iter().any(|b| b == "Right"),
            "LT" => self.lt > 20 || self.buttons.iter().any(|b| b == "LT"),
            "RT" => self.rt > 20 || self.buttons.iter().any(|b| b == "RT"),
            other => self.buttons.iter().any(|b| b == other),
        }
    }

    pub fn set_button(&mut self, name: &str, pressed: bool) {
        if pressed {
            if !self.buttons.iter().any(|b| b == name) {
                self.buttons.push(name.to_string());
            }
        } else {
            self.buttons.retain(|b| b != name);
        }
    }

    pub fn is_physical_idx_pressed(&self, idx: usize) -> bool {
        match crate::protocol::PHYSICAL_BUTTONS.get(idx).copied() {
            Some(name) => self.is_pressed(name),
            None => false,
        }
    }
}

pub fn parse_dinput(report: &[u8]) -> Option<DInputState> {
    if (report.len() != 12 && report.len() != 34) || !matches!(report[0], 0x01 | 0x03 | 0x04) {
        return None;
    }
    const BTN_GROUPS: &[&[Option<&str>]] = &[
        &[
            Some("A"),
            Some("B"),
            Some("P1"),
            Some("X"),
            Some("Y"),
            Some("P2"),
            Some("LB"),
            Some("RB"),
        ],
        &[
            None,
            None,
            Some("Select"),
            Some("Start"),
            Some("Home"),
            Some("L3"),
            Some("R3"),
        ],
        &[Some("P3"), Some("P4")],
    ];
    const HATS: [(i8, i8); 8] = [
        (0, -1),
        (1, -1),
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
    ];

    let hat_idx = (report[1] & 0x0F) as usize;
    let (hat_x, hat_y) = if hat_idx < 8 { HATS[hat_idx] } else { (0, 0) };

    let mut buttons = Vec::new();
    for (g_idx, group) in BTN_GROUPS.iter().enumerate() {
        let bits = report[8 + g_idx];
        for (bit, name) in group.iter().enumerate() {
            if let Some(n) = name {
                if bits & (1 << bit) != 0 {
                    buttons.push((*n).to_string());
                }
            }
        }
    }

    let battery = if report.len() == 34 {
        let b = report[14] & 0x7F;
        if b <= 100 { Some(b) } else { None }
    } else {
        None
    };

    let imu = if report.len() == 34 && report[15..27].iter().any(|&b| b != 0) {
        let ax = i16::from_le_bytes([report[15], report[16]]) as f32 / 4096.0;
        let ay = i16::from_le_bytes([report[17], report[18]]) as f32 / 4096.0;
        let az = i16::from_le_bytes([report[19], report[20]]) as f32 / 4096.0;
        let gx = i16::from_le_bytes([report[21], report[22]]) as f32 / 16.4;
        let gy = i16::from_le_bytes([report[23], report[24]]) as f32 / 16.4;
        let gz = i16::from_le_bytes([report[25], report[26]]) as f32 / 16.4;
        Some([gx, gy, gz, ax, ay, az])
    } else {
        None
    };

    Some(DInputState {
        buttons,
        lx: report[2],
        ly: report[3],
        rx: report[4],
        ry: report[5],
        rt: report[6],
        lt: report[7],
        hat_x,
        hat_y,
        battery,
        imu,
    })
}

pub fn format_keycode(code: u32) -> String {
    if code == 0 {
        return "None".to_string();
    }
    if let Some((name, _)) = KEYCODE_TABLE.iter().find(|(_, c)| *c == code) {
        return (*name).to_string();
    }
    let mut parts = Vec::new();
    let mut mask = 0u32;
    for (name, bit) in COMBO_BITS {
        if code & bit != 0 {
            parts.push(*name);
            mask |= bit;
        }
    }
    if parts.len() > 1 && mask == code {
        return parts.join("+");
    }
    format!("0x{:08x}", code)
}

pub fn short_keycode_label(code: u32) -> String {
    if code == 0 {
        return "—".to_string();
    }
    match code {
        0x0000_0001 => "≡".to_string(),
        0x0000_0008 => "⧉".to_string(),
        0x0000_0200 => "↑".to_string(),
        0x0000_0100 => "↓".to_string(),
        0x0000_0080 => "←".to_string(),
        0x0000_0040 => "→".to_string(),
        0x0200_0000 => "PR".to_string(),
        0x0400_0000 => "PL".to_string(),
        0x0020_0000 => "L4".to_string(),
        0x4000_0000 => "R4".to_string(),
        _ => format_keycode(code),
    }
}

pub fn decode_utf16be_name(raw: &[u8]) -> String {
    if raw.contains(&0xFF) {
        return String::new();
    }
    let mut units = Vec::with_capacity(raw.len() / 2);
    for chunk in raw.as_chunks::<2>().0 {
        let u = u16::from_be_bytes([chunk[0], chunk[1]]);
        if u == 0 {
            break;
        }
        units.push(u);
    }
    String::from_utf16_lossy(&units)
}

pub fn encode_utf16be_name(name: &str, out: &mut [u8]) {
    out.fill(0);
    let mut i = 0;
    for unit in name.encode_utf16().take(out.len() / 2) {
        let bytes = unit.to_be_bytes();
        out[i] = bytes[0];
        out[i + 1] = bytes[1];
        i += 2;
    }
}

fn read_u32_le(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

fn write_u32_le(buf: &mut [u8], off: usize, v: u32) {
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

fn read_f32_le(buf: &[u8], off: usize) -> f32 {
    let v = f32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]]);
    if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.5 }
}

fn write_f32_le(buf: &mut [u8], off: usize, v: f32) {
    buf[off..off + 4].copy_from_slice(&v.clamp(0.0, 1.0).to_le_bytes());
}

/// Decoded macro step (10 bytes on flash).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MacroStep {
    pub duration_ms: u16,
    pub buttons: u16,
    pub analog_trigger: u16,
    pub lx: u8,
    pub ly: u8,
    pub rx: u8,
    pub ry: u8,
}

impl Default for MacroStep {
    fn default() -> Self {
        Self {
            duration_ms: 50,
            buttons: 0x2000, // A
            analog_trigger: 0,
            lx: 0x7F,
            ly: 0x7F,
            rx: 0x7F,
            ry: 0x7F,
        }
    }
}

impl MacroStep {
    pub fn to_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[0..2].copy_from_slice(&self.duration_ms.to_le_bytes());
        b[2..4].copy_from_slice(&self.buttons.to_le_bytes());
        b[4..6].copy_from_slice(&self.analog_trigger.to_le_bytes());
        b[6] = self.lx;
        b[7] = self.ly;
        b[8] = self.rx;
        b[9] = self.ry;
        b
    }

    pub fn from_bytes(b: &[u8]) -> Self {
        Self {
            duration_ms: u16::from_le_bytes([b[0], b[1]]),
            buttons: u16::from_le_bytes([b[2], b[3]]),
            analog_trigger: u16::from_le_bytes([b[4], b[5]]),
            lx: b[6],
            ly: b[7],
            rx: b[8],
            ry: b[9],
        }
    }
}

/// Encode a slice of macro steps into raw flash bytes (10 bytes/step, max 409 steps per 4096B area).
pub fn encode_macro_steps(steps: &[MacroStep]) -> Vec<u8> {
    let max_steps = MACRO_AREA / 10;
    let take = steps.len().min(max_steps);
    let mut out = Vec::with_capacity(take * 10);
    for step in &steps[..take] {
        out.extend_from_slice(&step.to_bytes());
    }
    out
}

/// Decode raw flash bytes into up to `count` macro steps (10 bytes/step).
pub fn decode_macro_steps(raw: &[u8], count: usize) -> Vec<MacroStep> {
    let max_steps = (raw.len() / 10).min(count).min(MACRO_AREA / 10);
    let mut steps = Vec::with_capacity(max_steps);
    for i in 0..max_steps {
        let slice = &raw[i * 10..(i + 1) * 10];
        if slice.iter().all(|&b| b == 0xFF) {
            break;
        }
        steps.push(MacroStep::from_bytes(slice));
    }
    steps
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MacroRecord {
    pub name: String,
    pub gamepad_mode: u8,
    pub max_steps: u16,
    pub offset: u16,
    pub key_map: u32,
    pub cycles_num: u32, // 1 = single, n = repeat, u32::MAX = loop
    pub interval_ms: u32,
    pub uniform_interval: bool,
    pub uniform_ms: u16,
    pub steps: Vec<MacroStep>,
}

impl Default for MacroRecord {
    fn default() -> Self {
        Self {
            name: String::new(),
            gamepad_mode: 3,
            max_steps: 0,
            offset: 0,
            key_map: 0,
            cycles_num: 1,
            interval_ms: 50,
            uniform_interval: false,
            uniform_ms: 50,
            steps: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileSlot {
    pub enabled: bool,
    pub name: String,
    pub rumble_left: f32,
    pub rumble_right: f32,
    pub ls_start: u8,
    pub ls_end: u8,
    pub rs_start: u8,
    pub rs_end: u8,
    pub lt_start: u8,
    pub lt_end: u8,
    pub rt_start: u8,
    pub rt_end: u8,
    pub trigger_rumble_left: u8,
    pub trigger_rumble_right: u8,
    pub features: u32,
    pub mappings: [u32; 22],
    pub macros: [MacroRecord; 4],
    pub sixaxis_key: u32,
    pub sixaxis_trigger_mode: u8,
    pub sixaxis_sensitivity: u8,
    pub sixaxis_dead_comp: u8,
    pub sixaxis_mapping_type: u8,
    pub led_dynamic_color: u32,
    pub led_dynamic_bg: u32,
    pub led_hotwheel_color: u32,
    pub led_hotwheel_bg: u32,
    pub led_hotwheel_speed: u8,
    pub led_custom: [u32; 24],
}

impl Default for ProfileSlot {
    fn default() -> Self {
        Self {
            enabled: true,
            name: "Profile 1".to_string(),
            rumble_left: 0.75,
            rumble_right: 0.75,
            ls_start: 0,
            ls_end: 128,
            rs_start: 0,
            rs_end: 128,
            lt_start: 0,
            lt_end: 255,
            rt_start: 0,
            rt_end: 255,
            trigger_rumble_left: 50,
            trigger_rumble_right: 50,
            features: 0,
            mappings: default_mappings(),
            macros: std::array::from_fn(|i| MacroRecord {
                offset: (i * MACRO_AREA) as u16,
                ..Default::default()
            }),
            sixaxis_key: 0x0000_4000, // LT
            sixaxis_trigger_mode: 0,
            sixaxis_sensitivity: 5,
            sixaxis_dead_comp: 20,
            sixaxis_mapping_type: 0,
            led_dynamic_color: 0x00FF_0088,
            led_dynamic_bg: 0x0000_88FF,
            led_hotwheel_color: 0x0000_C8FF,
            led_hotwheel_bg: 0x0010_2040,
            led_hotwheel_speed: 8,
            led_custom: [0x0000_B4FF; 24],
        }
    }
}

pub fn default_mappings() -> [u32; 22] {
    [
        0x0000_2000, // A
        0x0000_1000, // B
        0x0000_0010, // X
        0x0000_0020, // Y
        0x0000_0400, // LB
        0x0000_0800, // RB
        0x0000_4000, // LT
        0x0000_8000, // RT
        0x0000_0002, // L3
        0x0000_0004, // R3
        0x0000_0008, // Select
        0x0000_0001, // Start
        0x0001_0000, // Star -> Menu
        0x0002_0000, // Home
        0x0000_0200, // Up
        0x0000_0100, // Down
        0x0000_0080, // Left
        0x0000_0040, // Right
        0x0000_0000, // P1 (PR)
        0x0000_0000, // P2 (PL)
        0x0000_0000, // P3 (L4)
        0x0000_0000, // P4 (R4)
    ]
}

impl ProfileSlot {
    pub fn has_feature(&self, bit: u32) -> bool {
        self.features & bit != 0
    }

    pub fn set_feature(&mut self, bit: u32, on: bool) {
        if on {
            self.features |= bit;
        } else {
            self.features &= !bit;
        }
    }

    pub fn lt_start_pct(&self) -> u8 {
        ((self.lt_start as u16 * 100) / 255) as u8
    }
    pub fn lt_end_pct(&self) -> u8 {
        ((self.lt_end as u16 * 100) / 255) as u8
    }
    pub fn rt_start_pct(&self) -> u8 {
        ((self.rt_start as u16 * 100) / 255) as u8
    }
    pub fn rt_end_pct(&self) -> u8 {
        ((self.rt_end as u16 * 100) / 255) as u8
    }
    pub fn set_lt_pct(&mut self, start: u8, end: u8) {
        let s = start.min(end.saturating_sub(1)).min(99);
        let e = end.max(s + 1).min(100);
        self.lt_start = ((s as u16 * 255) / 100) as u8;
        self.lt_end = ((e as u16 * 255) / 100) as u8;
    }
    pub fn set_rt_pct(&mut self, start: u8, end: u8) {
        let s = start.min(end.saturating_sub(1)).min(99);
        let e = end.max(s + 1).min(100);
        self.rt_start = ((s as u16 * 255) / 100) as u8;
        self.rt_end = ((e as u16 * 255) / 100) as u8;
    }
}

/// Complete 1592-byte Ultimate 2 configuration record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigRecord {
    pub gamepad_mode: u16,
    pub cur_slot: u16,
    pub slots: [ProfileSlot; 3],
    pub active_theme: LedTheme,
}

impl Default for ConfigRecord {
    fn default() -> Self {
        let mut s0 = ProfileSlot {
            name: "MasterChief1".to_string(),
            led_dynamic_color: 0x0000_B4FF,
            led_dynamic_bg: 0x00FF_0088,
            ..Default::default()
        };
        s0.macros[0] = MacroRecord {
            name: "Combo A-B-Y".to_string(),
            gamepad_mode: 3,
            max_steps: 9,
            offset: 0,
            key_map: 0x0200_0000, // PR
            cycles_num: 1,
            interval_ms: 50,
            uniform_interval: false,
            uniform_ms: 50,
            steps: vec![
                MacroStep { duration_ms: 47, buttons: 0x2000, ..Default::default() },
                MacroStep { duration_ms: 31, buttons: 0x1000, ..Default::default() },
                MacroStep { duration_ms: 40, buttons: 0x2000, ..Default::default() },
                MacroStep { duration_ms: 35, buttons: 0x0020, ..Default::default() },
                MacroStep { duration_ms: 42, buttons: 0x0020, ..Default::default() },
                MacroStep { duration_ms: 30, buttons: 0x0010, ..Default::default() },
                MacroStep { duration_ms: 88, buttons: 0x0400, ..Default::default() },
                MacroStep { duration_ms: 156, buttons: 0x0400, ..Default::default() },
                MacroStep { duration_ms: 50, buttons: 0x0800, ..Default::default() },
            ],
        };

        let mut s1 = ProfileSlot {
            name: "FPS Pro".to_string(),
            lt_end: 128,
            rt_end: 128,
            ls_start: 5,
            rs_start: 4,
            rumble_left: 0.35,
            rumble_right: 0.35,
            sixaxis_sensitivity: 7,
            sixaxis_dead_comp: 12,
            ..Default::default()
        };
        s1.mappings[18] = 0x0000_2000; // PR -> A
        s1.mappings[19] = 0x0000_1000; // PL -> B
        s1.mappings[20] = 0x0000_0010; // L4 -> X
        s1.mappings[21] = 0x0000_0020; // R4 -> Y

        let s2 = ProfileSlot {
            name: "Racing".to_string(),
            enabled: false,
            lt_end: 255,
            rt_end: 255,
            rumble_left: 1.0,
            rumble_right: 0.85,
            led_dynamic_color: 0x00FF_4400,
            led_dynamic_bg: 0x00FF_AA00,
            ..Default::default()
        };

        Self {
            gamepad_mode: 3,
            cur_slot: 0,
            slots: [s0, s1, s2],
            active_theme: LedTheme::Dynamic,
        }
    }
}

impl ConfigRecord {
    pub fn decode(buf: &[u8]) -> Option<Self> {
        if buf.len() < CFG_SIZE {
            return None;
        }
        let (ld_base, lh_base, lc_base) = led_section_offsets(buf.len());
        let gamepad_mode = u16::from_le_bytes([buf[16], buf[17]]);
        let raw_slot = u16::from_le_bytes([buf[18], buf[19]]);
        let cur_slot = if raw_slot <= 2 { raw_slot } else { 0 };

        let slots = std::array::from_fn(|s| {
            let enabled = read_u32_le(buf, 4 * s) == FLAG_ENABLED;
            let raw_name = &buf[20 + 32 * s..20 + 32 * s + 32];
            let mut name = decode_utf16be_name(raw_name);
            if name.trim().is_empty() {
                name = format!("Profile {}", s + 1);
            }

            let ro = 116 + 12 * s;
            let rumble_left = read_f32_le(buf, ro + 4);
            let rumble_right = read_f32_le(buf, ro + 8);

            let so = 152 + 8 * s;
            let ls_start = buf[so + 4].min(127);
            let ls_end = buf[so + 5].min(128).max(ls_start.saturating_add(1));
            let rs_start = buf[so + 6].min(127);
            let rs_end = buf[so + 7].min(128).max(rs_start.saturating_add(1));

            let to = 176 + 8 * s;
            let (lt_start, lt_end, rt_start, rt_end) = if read_u32_le(buf, to) == FLAG_ENABLED {
                let ls = buf[to + 4].min(254);
                let le = buf[to + 5].max(ls.saturating_add(1));
                let rs = buf[to + 6].min(254);
                let re = buf[to + 7].max(rs.saturating_add(1));
                (ls, le, rs, re)
            } else {
                (0, 255, 0, 255)
            };

            let fo = 200 + 8 * s;
            let features = {
                let raw = read_u32_le(buf, fo + 4);
                if raw == u32::MAX { 0 } else { raw }
            };

            let mo = 224 + 92 * s;
            let mut mappings = default_mappings();
            if read_u32_le(buf, mo) == FLAG_ENABLED {
                for (i, mapping) in mappings.iter_mut().enumerate() {
                    let v = read_u32_le(buf, mo + 4 + 4 * i);
                    if v != u32::MAX {
                        *mapping = v;
                    }
                }
            }

            let mco = 500 + 216 * s;
            let macros = std::array::from_fn(|r| {
                let rec = mco + 8 + 52 * r;
                let mname = decode_utf16be_name(&buf[rec..rec + 32]);
                let mode = buf[rec + 32];
                let max_steps = u16::from_le_bytes([buf[rec + 34], buf[rec + 35]]);
                let offset = u16::from_le_bytes([buf[rec + 36], buf[rec + 37]]);
                let key_map = {
                    let v = read_u32_le(buf, rec + 40);
                    if v == u32::MAX { 0 } else { v }
                };
                let cycles_num = {
                    let v = read_u32_le(buf, rec + 44);
                    if v == 0 { 1 } else { v }
                };
                let interval_ms = {
                    let v = read_u32_le(buf, rec + 48);
                    if v == u32::MAX { 50 } else { v }
                };
                MacroRecord {
                    name: mname,
                    gamepad_mode: if mode == 0xFF { 3 } else { mode },
                    max_steps: if max_steps == 0xFFFF { 0 } else { max_steps },
                    offset: if offset == 0xFFFF { (r * MACRO_AREA) as u16 } else { offset },
                    key_map,
                    cycles_num,
                    interval_ms,
                    uniform_interval: false,
                    uniform_ms: 50,
                    steps: Vec::new(),
                }
            });

            let xro = 1148 + 8 * s;
            let trigger_rumble_left = buf[xro + 5].min(100);
            let trigger_rumble_right = buf[xro + 7].min(100);

            let gyo = 1172 + 12 * s;
            let sixaxis_key = {
                let v = read_u32_le(buf, gyo + 4);
                if v == u32::MAX { 0 } else { v }
            };
            let sixaxis_trigger_mode = if buf[gyo + 8] == 0xFF { 0 } else { buf[gyo + 8] };
            let sixaxis_sensitivity = if buf[gyo + 9] == 0xFF { 5 } else { buf[gyo + 9].clamp(1, 10) };
            let sixaxis_dead_comp = if buf[gyo + 10] == 0xFF { 20 } else { buf[gyo + 10].min(100) };
            let sixaxis_mapping_type = if buf[gyo + 11] == 0xFF { 0 } else { buf[gyo + 11] };

            let ldo = ld_base + 12 * s;
            let (led_dynamic_color, led_dynamic_bg) = if read_u32_le(buf, ldo) == FLAG_ENABLED {
                (
                    read_u32_le(buf, ldo + 4) & 0x00FF_FFFF,
                    read_u32_le(buf, ldo + 8) & 0x00FF_FFFF,
                )
            } else {
                (0x0000_B4FF, 0x00FF_0088)
            };

            let lho = lh_base + 16 * s;
            let (led_hotwheel_color, led_hotwheel_bg, led_hotwheel_speed) =
                if read_u32_le(buf, lho) == FLAG_ENABLED {
                    (
                        read_u32_le(buf, lho + 4) & 0x00FF_FFFF,
                        read_u32_le(buf, lho + 8) & 0x00FF_FFFF,
                        buf[lho + 12].clamp(1, 15),
                    )
                } else {
                    (0x0000_C8FF, 0x0010_2040, 8)
                };

            let lco = lc_base + 100 * s;
            let led_custom = if read_u32_le(buf, lco) == FLAG_ENABLED {
                std::array::from_fn(|i| {
                    let c = read_u32_le(buf, lco + 4 + 4 * i);
                    if c == u32::MAX { 0x0000_B4FF } else { c & 0x00FF_FFFF }
                })
            } else {
                [0x0000_B4FF; 24]
            };

            ProfileSlot {
                enabled,
                name,
                rumble_left,
                rumble_right,
                ls_start,
                ls_end,
                rs_start,
                rs_end,
                lt_start,
                lt_end,
                rt_start,
                rt_end,
                trigger_rumble_left,
                trigger_rumble_right,
                features,
                mappings,
                macros,
                sixaxis_key,
                sixaxis_trigger_mode,
                sixaxis_sensitivity,
                sixaxis_dead_comp,
                sixaxis_mapping_type,
                led_dynamic_color,
                led_dynamic_bg,
                led_hotwheel_color,
                led_hotwheel_bg,
                led_hotwheel_speed,
                led_custom,
            }
        });

        Some(Self {
            gamepad_mode,
            cur_slot,
            slots,
            active_theme: LedTheme::Dynamic,
        })
    }

    pub fn encode(&self, base: Option<&[u8]>) -> Vec<u8> {
        let size = base.map(|b| b.len()).unwrap_or(CFG_SIZE).max(CFG_SIZE);
        self.encode_with_size(base, size)
    }

    pub fn encode_with_size(&self, base: Option<&[u8]>, size: usize) -> Vec<u8> {
        let cfg_size = size.max(CFG_SIZE);
        let (ld_base, lh_base, lc_base) = led_section_offsets(cfg_size);
        let mut buf = vec![0xFFu8; cfg_size];
        if let Some(b) = base {
            let n = b.len().min(cfg_size);
            buf[..n].copy_from_slice(&b[..n]);
        } else {
            buf.fill(0);
        }

        buf[16..18].copy_from_slice(&self.gamepad_mode.to_le_bytes());
        buf[18..20].copy_from_slice(&self.cur_slot.to_le_bytes());

        for (s, slot) in self.slots.iter().enumerate() {
            write_u32_le(&mut buf, 4 * s, if slot.enabled { FLAG_ENABLED } else { FLAG_DISABLED });
            encode_utf16be_name(&slot.name, &mut buf[20 + 32 * s..20 + 32 * s + 32]);

            let ro = 116 + 12 * s;
            write_u32_le(&mut buf, ro, FLAG_ENABLED);
            write_f32_le(&mut buf, ro + 4, slot.rumble_left);
            write_f32_le(&mut buf, ro + 8, slot.rumble_right);

            let so = 152 + 8 * s;
            write_u32_le(&mut buf, so, FLAG_ENABLED);
            buf[so + 4] = slot.ls_start;
            buf[so + 5] = slot.ls_end;
            buf[so + 6] = slot.rs_start;
            buf[so + 7] = slot.rs_end;

            let to = 176 + 8 * s;
            write_u32_le(&mut buf, to, FLAG_ENABLED);
            buf[to + 4] = slot.lt_start;
            buf[to + 5] = slot.lt_end;
            buf[to + 6] = slot.rt_start;
            buf[to + 7] = slot.rt_end;

            let fo = 200 + 8 * s;
            write_u32_le(&mut buf, fo, FLAG_ENABLED);
            write_u32_le(&mut buf, fo + 4, slot.features);

            let mo = 224 + 92 * s;
            write_u32_le(&mut buf, mo, FLAG_ENABLED);
            for (i, &code) in slot.mappings.iter().enumerate() {
                write_u32_le(&mut buf, mo + 4 + 4 * i, code);
            }

            let mco = 500 + 216 * s;
            write_u32_le(&mut buf, mco, FLAG_ENABLED);
            let active_cnt = slot.macros.iter().filter(|m| !m.steps.is_empty() || m.max_steps > 0).count();
            buf[mco + 4] = active_cnt as u8;
            for (r, mac) in slot.macros.iter().enumerate() {
                let rec = mco + 8 + 52 * r;
                encode_utf16be_name(&mac.name, &mut buf[rec..rec + 32]);
                buf[rec + 32] = mac.gamepad_mode;
                buf[rec + 33] = 0;
                let step_cnt = if mac.steps.is_empty() { mac.max_steps } else { mac.steps.len() as u16 };
                buf[rec + 34..rec + 36].copy_from_slice(&step_cnt.to_le_bytes());
                buf[rec + 36..rec + 38].copy_from_slice(&mac.offset.to_le_bytes());
                write_u32_le(&mut buf, rec + 40, mac.key_map);
                write_u32_le(&mut buf, rec + 44, mac.cycles_num);
                write_u32_le(&mut buf, rec + 48, mac.interval_ms);
            }

            let xro = 1148 + 8 * s;
            write_u32_le(&mut buf, xro, FLAG_ENABLED);
            buf[xro + 5] = slot.trigger_rumble_left;
            buf[xro + 7] = slot.trigger_rumble_right;

            let gyo = 1172 + 12 * s;
            write_u32_le(&mut buf, gyo, FLAG_ENABLED);
            write_u32_le(&mut buf, gyo + 4, slot.sixaxis_key);
            buf[gyo + 8] = slot.sixaxis_trigger_mode;
            buf[gyo + 9] = slot.sixaxis_sensitivity;
            buf[gyo + 10] = slot.sixaxis_dead_comp;
            buf[gyo + 11] = slot.sixaxis_mapping_type;

            let ldo = ld_base + 12 * s;
            write_u32_le(&mut buf, ldo, FLAG_ENABLED);
            write_u32_le(&mut buf, ldo + 4, slot.led_dynamic_color);
            write_u32_le(&mut buf, ldo + 8, slot.led_dynamic_bg);

            let lho = lh_base + 16 * s;
            write_u32_le(&mut buf, lho, FLAG_ENABLED);
            write_u32_le(&mut buf, lho + 4, slot.led_hotwheel_color);
            write_u32_le(&mut buf, lho + 8, slot.led_hotwheel_bg);
            buf[lho + 12] = slot.led_hotwheel_speed;

            let lco = lc_base + 100 * s;
            write_u32_le(&mut buf, lco, FLAG_ENABLED);
            for (i, &c) in slot.led_custom.iter().enumerate() {
                write_u32_le(&mut buf, lco + 4 + 4 * i, c);
            }
        }

        let crc = crc16_modbus(&buf[16..]);
        write_u32_le(&mut buf, 12, crc as u32);
        buf
    }

    pub fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(s)
    }
}

impl ProfileSlot {
    pub fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_crc16_modbus_vector() {
        assert_eq!(crc16_modbus(b"123456789"), 0x4B37);
    }

    #[test]
    fn test_config_roundtrip() {
        let cfg = ConfigRecord::default();
        let raw = cfg.encode(None);
        assert_eq!(raw.len(), CFG_SIZE);
        let decoded = ConfigRecord::decode(&raw).expect("decode should succeed");
        assert_eq!(decoded.cur_slot, cfg.cur_slot);
        assert_eq!(decoded.slots[0].name, "MasterChief1");
        assert_eq!(decoded.slots[1].name, "FPS Pro");
        assert_eq!(decoded.slots[1].lt_end, 128);
        assert_eq!(decoded.slots[1].mappings[18], 0x0000_2000);
        assert!(!decoded.slots[2].enabled);
    }

    #[test]
    fn test_u2_bt_2768_roundtrip() {
        let mut cfg = ConfigRecord::default();
        cfg.slots[0].led_dynamic_color = 0x00FF_0000;
        cfg.slots[0].led_dynamic_bg = 0x0000_00FF;
        cfg.slots[0].led_hotwheel_color = 0x0000_FF00;
        cfg.slots[0].led_hotwheel_bg = 0x0000_00FF;
        cfg.slots[0].led_hotwheel_speed = 5;
        cfg.slots[0].led_custom[0] = 0x00FF_0000;
        cfg.slots[0].led_custom[12] = 0x0000_00FF;

        let raw = cfg.encode_with_size(None, CFG_SIZE_U2_BT);
        assert_eq!(raw.len(), CFG_SIZE_U2_BT);
        assert_eq!(read_u32_le(&raw, 2384), FLAG_ENABLED);
        assert_eq!(read_u32_le(&raw, 2388), 0x00FF_0000);
        assert_eq!(read_u32_le(&raw, 2420), FLAG_ENABLED);
        assert_eq!(read_u32_le(&raw, 2424), 0x0000_FF00);
        assert_eq!(raw[2432], 5);
        assert_eq!(read_u32_le(&raw, 2468), FLAG_ENABLED);
        assert_eq!(read_u32_le(&raw, 2472), 0x00FF_0000);

        let decoded = ConfigRecord::decode(&raw).expect("2768 decode should succeed");
        assert_eq!(decoded.slots[0].led_dynamic_color, 0x00FF_0000);
        assert_eq!(decoded.slots[0].led_dynamic_bg, 0x0000_00FF);
        assert_eq!(decoded.slots[0].led_hotwheel_color, 0x0000_FF00);
        assert_eq!(decoded.slots[0].led_hotwheel_bg, 0x0000_00FF);
        assert_eq!(decoded.slots[0].led_hotwheel_speed, 5);
        assert_eq!(decoded.slots[0].led_custom[0], 0x00FF_0000);
        assert_eq!(decoded.slots[0].led_custom[12], 0x0000_00FF);
    }

    #[test]
    fn test_erased_flash_triggers_do_not_overflow() {
        let mut buf = [0xFFu8; CFG_SIZE];
        buf[18..20].copy_from_slice(&6u16.to_le_bytes()); // out-of-range cur_slot
        let decoded = ConfigRecord::decode(&buf).expect("erased flash should decode safely");
        assert_eq!(decoded.cur_slot, 0);
        for slot in &decoded.slots {
            assert_eq!(slot.lt_start, 0);
            assert_eq!(slot.lt_end, 255);
            assert_eq!(slot.rt_start, 0);
            assert_eq!(slot.rt_end, 255);
            assert_eq!(slot.led_dynamic_color, 0x0000_B4FF);
            assert_eq!(slot.led_hotwheel_speed, 8);
        }
    }

    #[test]
    #[ignore]
    fn test_live_hardware_rgb_roundtrip() {
        let mut conn = crate::device::ControllerConnection::auto_connect()
            .expect("controller should be connected");
        assert!(conn.info.can_write_config, "config channel required");
        let raw = conn.read_config().expect("read_config failed");
        let _cfg = ConfigRecord::decode(&raw).expect("decode failed");

        let custom = [0x005A_C8FA; 24];
        conn.apply_led_config(
            0,
            LedTheme::Dynamic,
            0x00EF_4444,
            0x003B_82F6,
            0x005A_C8FA,
            0x00A8_55F7,
            8,
            &custom,
        )
        .expect("apply Dynamic failed");
        assert_eq!(conn.get_led_theme(), Some(LedTheme::Dynamic));

        let rb = conn.read_config().expect("readback failed");
        let dec = ConfigRecord::decode(&rb).expect("decode readback failed");
        assert_eq!(dec.cur_slot, 0);
        assert!(dec.slots[0].enabled);
        assert_eq!(dec.slots[0].led_dynamic_color, 0x00EF_4444);
        assert_eq!(dec.slots[0].led_dynamic_bg, 0x003B_82F6);

        let stored_crc = u32::from_le_bytes([rb[12], rb[13], rb[14], rb[15]]);
        let calc_crc = crc16_modbus(&rb[16..]) as u32;
        assert_eq!(stored_crc, calc_crc, "CRC mismatch on controller flash");

        conn.apply_led_config(
            0,
            LedTheme::Hotwheel,
            0x00EF_4444,
            0x003B_82F6,
            0x005A_C8FA,
            0x00A8_55F7,
            8,
            &custom,
        )
        .expect("apply Hotwheel failed");
        assert_eq!(conn.get_led_theme(), Some(LedTheme::Hotwheel));

        let rb2 = conn.read_config().expect("readback2 failed");
        let dec2 = ConfigRecord::decode(&rb2).expect("decode readback2 failed");
        assert_eq!(dec2.slots[0].led_hotwheel_color, 0x005A_C8FA);
        assert_eq!(dec2.slots[0].led_hotwheel_bg, 0x00A8_55F7);
        assert_eq!(dec2.slots[0].led_hotwheel_speed, 8);
    }

    #[test]
    fn test_trigger_pct_bounds() {
        let mut slot = ProfileSlot::default();
        slot.set_lt_pct(0, 100);
        assert_eq!(slot.lt_start_pct(), 0);
        assert_eq!(slot.lt_end_pct(), 100);
        slot.set_lt_pct(255, 255);
        assert!(slot.lt_start_pct() < slot.lt_end_pct());
        assert!(slot.lt_end_pct() <= 100);
    }

    #[test]
    fn test_dinput_parse_34_bytes() {
        let mut rep = [0u8; 34];
        rep[0] = 0x01;
        rep[1] = 0x00; // hat up
        rep[2] = 128;
        rep[3] = 64;
        rep[8] = 0x01 | 0x04; // A + P1
        rep[10] = 0x01; // P3
        rep[14] = 73; // 73% battery
        let st = parse_dinput(&rep).expect("should parse 34-byte report");
        assert!(st.is_pressed("A"));
        assert!(st.is_pressed("P1"));
        assert!(st.is_pressed("P3"));
        assert!(st.is_pressed("Up"));
        assert_eq!(st.battery, Some(73));
    }

    #[test]
    fn test_trigger_bar_ratios_never_panic() {
        for s in [0u8, 1, 50, 98, 99, 100, 255] {
            for e in [0u8, 1, 50, 98, 99, 100, 255] {
                let (sp, wp) = crate::views::trigger::compute_trigger_bar_ratios(s, e);
                assert!((0.0..=1.0).contains(&sp));
                assert!(wp >= 0.01 && sp + wp <= 1.0001);
            }
        }
    }

    #[test]
    fn test_macro_steps_flash_roundtrip() {
        let steps = vec![
            MacroStep { duration_ms: 45, buttons: 0x2000, ..Default::default() },
            MacroStep { duration_ms: 120, buttons: 0x0400 | 0x0800, ..Default::default() },
            MacroStep { duration_ms: 30, buttons: 0x0080, ..Default::default() },
        ];
        let raw = encode_macro_steps(&steps);
        assert_eq!(raw.len(), 30);
        let decoded = decode_macro_steps(&raw, 10);
        assert_eq!(decoded.len(), 3);
        assert_eq!(decoded[0].duration_ms, 45);
        assert_eq!(decoded[0].buttons, 0x2000);
        assert_eq!(decoded[1].duration_ms, 120);
        assert_eq!(decoded[1].buttons, 0x0C00);
        assert_eq!(decoded[2].buttons, 0x0080);
    }

    #[test]
    fn test_profile_slot_json_roundtrip() {
        let mut slot = ProfileSlot {
            name: "Tournament".to_string(),
            ..Default::default()
        };
        slot.mappings[18] = 0x0400 | 0x0800; // LB+RB combo
        let json = slot.to_json_pretty().expect("serialize should succeed");
        let parsed = ProfileSlot::from_json(&json).expect("deserialize should succeed");
        assert_eq!(parsed.name, "Tournament");
        assert_eq!(parsed.mappings[18], 0x0C00);
    }

    #[test]
    fn test_circularity_error_pct() {
        assert!(crate::app::circularity_error_pct(&[1.0; 4]).is_none());
        let perfect = crate::app::circularity_error_pct(&[1.0; 16]).unwrap();
        assert!(perfect < 0.01);
        let err = crate::app::circularity_error_pct(&[1.1; 16]).unwrap();
        assert!((err - 10.0).abs() < 0.05);
    }

    #[test]
    fn test_u2_bt_2768_layout_roundtrip() {
        let mut cfg = ConfigRecord::default();
        cfg.slots[1].led_dynamic_color = 0x0011_2233;
        cfg.slots[1].led_dynamic_bg = 0x0044_5566;
        cfg.slots[1].led_hotwheel_color = 0x00AA_BBCC;
        cfg.slots[1].led_hotwheel_speed = 11;
        cfg.slots[1].led_custom[0] = 0x00FF_00AA;
        cfg.slots[1].led_custom[23] = 0x0000_FFEE;

        let encoded = cfg.encode_with_size(None, CFG_SIZE_U2_BT);
        assert_eq!(encoded.len(), CFG_SIZE_U2_BT);

        let decoded = ConfigRecord::decode(&encoded).expect("should decode 2768B record");
        assert_eq!(decoded.slots[1].led_dynamic_color, 0x0011_2233);
        assert_eq!(decoded.slots[1].led_dynamic_bg, 0x0044_5566);
        assert_eq!(decoded.slots[1].led_hotwheel_color, 0x00AA_BBCC);
        assert_eq!(decoded.slots[1].led_hotwheel_speed, 11);
        assert_eq!(decoded.slots[1].led_custom[0], 0x00FF_00AA);
        assert_eq!(decoded.slots[1].led_custom[23], 0x0000_FFEE);
    }

    #[test]
    fn test_dinput_34_byte_imu_extraction() {
        let mut rep = [0u8; 34];
        rep[0] = 0x01;
        // az = +1.0g (4096), gx = +100 deg/s (1640)
        rep[19..21].copy_from_slice(&4096i16.to_le_bytes());
        rep[21..23].copy_from_slice(&1640i16.to_le_bytes());
        let st = parse_dinput(&rep).expect("should parse 34-byte IMU report");
        let imu = st.imu.expect("non-zero IMU payload should be parsed");
        assert!((imu[0] - 100.0).abs() < 0.2);
        assert!((imu[5] - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_stick_deadzone_remapping() {
        use crate::views::stick::apply_stick_deadzone;
        // Inside inner deadzone (16/128 = 0.125) -> snapped to (0, 0)
        let (x, y) = apply_stick_deadzone(0.05, 0.05, 16, 128);
        assert_eq!((x, y), (0.0, 0.0));
        // Beyond outer range (96/128 = 0.75) -> clamped to unit radius
        let (x2, y2) = apply_stick_deadzone(0.9, 0.0, 16, 96);
        assert!((x2 - 1.0).abs() < 0.01);
        assert!(y2.abs() < 0.01);
    }
}
