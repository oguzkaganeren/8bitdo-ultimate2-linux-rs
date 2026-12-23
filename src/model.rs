//! Precision-engineering dark design tokens combining padbench and reWASD.
//! Deep dark navy-slate canvas (#0B0E14), slate panels (#0F141D), controls (#151C28),
//! crisp 1px #1E293B hairline borders, sharp 2px-4px corners, ice-blue (#5AC8FA)
//! active/pressed/telemetry accent, and muted amber (#F2D675) modified/apply highlight.

use gpui_kit::{rgb, rgba, Rgba};

/// Main deep dark navy-slate canvas (`#0B0E14`).
pub fn bg_main() -> Rgba {
    rgb(0x0b0e14)
}

/// Slim 44px top header bar (`#0F141D`).
#[allow(dead_code)]
pub fn bg_header() -> Rgba {
    rgb(0x0f141d)
}

/// Left sidebar & inspector panel surface (`#0F141D`).
#[allow(dead_code)]
pub fn bg_sidebar() -> Rgba {
    rgb(0x0f141d)
}

/// Technical bento card / panel surface (subtle translucent dark slate).
pub fn bg_card() -> Rgba {
    rgba(0x0d1320d8)
}

/// Hover / active recessed surface.
pub fn bg_card_hover() -> Rgba {
    rgba(0x162135e6)
}

/// Inputs / pills / keycaps (`#151C28`).
pub fn bg_control() -> Rgba {
    rgb(0x151c28)
}

/// Wireframe controller body fill (`#111827`).
pub fn bg_controller() -> Rgba {
    rgb(0x111827)
}

/// Ultra-crisp 1px hairline border (`#1E293B`).
pub fn border_subtle() -> Rgba {
    rgb(0x1e293b)
}

/// Keycap / control 1px border (`#1E293B`).
pub fn border_keycap() -> Rgba {
    rgb(0x1e293b)
}

/// Controller wireframe outline stroke (`#475569`).
pub fn border_controller() -> Rgba {
    rgb(0x475569)
}

/// Secondary controller wireframe highlight stroke (`#64748B`).
pub fn border_controller_bright() -> Rgba {
    rgb(0x64748b)
}

/// Orthogonal leader line default stroke (`#334155`).
pub fn line_leader() -> Rgba {
    rgb(0x334155)
}

#[allow(dead_code)]
pub fn border_active() -> Rgba {
    rgb(0x5ac8fa)
}

/// High-contrast Ice Blue / Cyan accent (`#5AC8FA`).
pub fn accent_blue() -> Rgba {
    rgb(0x5ac8fa)
}

/// Subtle translucent Ice Blue fill (`rgba(90, 200, 250, 0.12)`).
pub fn accent_blue_dim() -> Rgba {
    rgba(0x5ac8fa1f)
}

/// Muted amber highlight for Apply / modified states (`#F2D675`).
pub fn accent_amber() -> Rgba {
    rgb(0xf2d675)
}

/// Subtle translucent amber tint (`rgba(242, 214, 117, 0.12)`).
pub fn accent_amber_dim() -> Rgba {
    rgba(0xf2d6751f)
}

/// Live connected status indicator (`#34D399`).
#[allow(dead_code)]
pub fn accent_green() -> Rgba {
    rgb(0x34d399)
}

#[allow(dead_code)]
pub fn accent_green_dim() -> Rgba {
    rgba(0x34d3991f)
}

pub fn accent_red() -> Rgba {
    rgb(0xef4444)
}

pub fn text_primary() -> Rgba {
    rgb(0xe2e8f0)
}

pub fn text_secondary() -> Rgba {
    rgb(0x94a3b8)
}

/// Micro-header / muted label text (`#64748B`).
pub fn text_muted() -> Rgba {
    rgb(0x64748b)
}

pub fn rgb_u32(c: u32) -> Rgba {
    rgb(c & 0x00FF_FFFF)
}

/// Builds an `Rgba` from a `0xRRGGBB` hex color and an `0..=255` alpha byte.
pub fn rgba_with_alpha(c: u32, alpha: u8) -> Rgba {
    rgba(((c & 0x00FF_FFFF) << 8) | (alpha as u32))
}

/// Monospace family used for technical values (`FW 1.10`, `PID 6012`, `88%`, `1000 Hz`, coords).
pub fn mono_font() -> &'static str {
    "monospace"
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppTab {
    Profiles,
    Mapping,
    Macros,
    Stick,
    Trigger,
    Vibration,
    Rgb,
    Motion,
    Settings,
}

impl AppTab {
    #[allow(dead_code)]
    pub const CONFIG_TABS: [AppTab; 7] = [
        AppTab::Mapping,
        AppTab::Macros,
        AppTab::Stick,
        AppTab::Trigger,
        AppTab::Vibration,
        AppTab::Rgb,
        AppTab::Motion,
    ];

    #[allow(dead_code)]
    pub const SYSTEM_TABS: [AppTab; 2] = [AppTab::Profiles, AppTab::Settings];

    pub fn label(&self) -> &'static str {
        match self {
            AppTab::Profiles => "Profiles",
            AppTab::Mapping => "Mapping",
            AppTab::Macros => "Macros",
            AppTab::Stick => "Sticks",
            AppTab::Trigger => "Triggers",
            AppTab::Vibration => "Vibration",
            AppTab::Rgb => "RGB Rings",
            AppTab::Motion => "Motion",
            AppTab::Settings => "Device",
        }
    }

    pub fn subtitle(&self) -> &'static str {
        match self {
            AppTab::Profiles => "ONBOARD SLOTS",
            AppTab::Mapping => "BUTTON SCHEMATIC",
            AppTab::Macros => "STEP SEQUENCER",
            AppTab::Stick => "TMR TELEMETRY & DEAD ZONES",
            AppTab::Trigger => "HALL EFFECT TRAVEL",
            AppTab::Vibration => "HAPTIC MOTORS",
            AppTab::Rgb => "FIRE RING LEDS",
            AppTab::Motion => "6-AXIS IMU TELEMETRY",
            AppTab::Settings => "HARDWARE & DIAGNOSTICS",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControllerSide {
    Front,
    Back,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RgbModeTab {
    Default,
    Custom,
}

pub const RGB_SWATCHES: [u32; 8] = [
    0xef4444, // Red
    0xa855f7, // Purple
    0x3b82f6, // Blue
    0x5ac8fa, // Ice Blue
    0x34d399, // Mint
    0xf2d675, // Amber
    0xf97316, // Orange
    0xec4899, // Pink
];

pub const GYRO_ACTIVATION_KEYS: &[(&str, u32)] = &[
    ("Always On", 0x0000_0000),
    ("LT / L2", 0x0000_4000),
    ("RT / R2", 0x0000_8000),
    ("LB / L1", 0x0000_0400),
    ("RB / R1", 0x0000_0800),
    ("L3", 0x0000_0002),
    ("R3", 0x0000_0004),
    ("P1 (PR)", 0x0200_0000),
    ("P2 (PL)", 0x0400_0000),
    ("P3 (L4)", 0x0020_0000),
    ("P4 (R4)", 0x4000_0000),
];
