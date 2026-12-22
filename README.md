# 8BitDo Ultimate 2 Linux Configurator

A native, GPU-accelerated Linux desktop configurator for the **8BitDo Ultimate 2** controller family, built in **Rust** with **[gpui-kit](https://crates.io/crates/gpui-kit)**.

Inspired by the reverse-engineered hardware protocol from [MiguelSanzBr/8bitdo-ultimate2-linux](https://github.com/MiguelSanzBr/8bitdo-ultimate2-linux) and designed with a precision-engineering dark UI, this app brings full onboard profile, button mapping, macro, TMR stick, Hall Effect trigger, vibration, Fire Ring RGB, and 6-axis gyro configuration directly to Linux — without Wine or Windows VMs.

![Button Mapping — Front View](docs/screenshots/mapping-front.png)

---

## Table of Contents

- [Features](#features)
- [Screenshots](#screenshots)
- [Supported Controllers & Connection Modes](#supported-controllers--connection-modes)
- [Getting Started](#getting-started)
  - [Arch Linux (AUR)](#arch-linux-aur)
  - [Prerequisites](#prerequisites)
  - [Build & Run](#build--run)
  - [Device Permissions Note](#device-permissions-note)
- [Architecture](#architecture)
- [Protocol Overview](#protocol-overview)
- [Acknowledgements](#acknowledgements)

---

## Features

- **Automatic Device Discovery & Keepalive**: Scans `/sys/class/hidraw` on startup and periodically in the background across **USB**, **2.4GHz Wireless Dongle**, and **Bluetooth / DInput**. Automatically holds the companion `/dev/input/js*` (or `event*`) node open so XInput firmware continues servicing configuration requests without stalling.
- **Preview Mode**: Launches cleanly even when no controller is connected, letting you explore and inspect every configuration view.
- **Onboard Profiles (`S1` – `S3`)**: Switch between the 3 hardware profile slots directly from the top HUD or the **Profiles** view, enable/disable individual slots, reset a slot to defaults, and commit changes to controller flash memory (`Apply` / `Sync All Slots`).
- **Button Mapping (Front & Back Schematics)**:
  - Interactive vector controller wireframe with orthogonal leader lines for both **Front** (`A/B/X/Y`, `View`, `Menu`, `L3/R3`, D-Pad) and **Back** (`LT/RT`, `LB/RB`, `L4/R4`, `PL/PR`) views.
  - Remap any of the 22 physical inputs to standard buttons, back paddles (`P1–P5`), `Screenshot`, `Turbo Single`, `Turbo Auto`, or directional stick outputs (`LS`/`RS` directions), with instant hardware write-through.
- **Macro Step Sequencer**:
  - Up to **4 macros per profile slot**.
  - Visual step timeline editor supporting **Single**, **Repeat (3x)**, and **Loop** execution modes.
  - Optional **Uniform interval time (ms)** override or per-step timing, plus quick step appending and one-click step removal.
- **TMR Analog Sticks**:
  - Dual live radar visualizers with real-time **drift percentage**, crosshair tracking, and raw `0–255` coordinates.
  - Independent **Inner Dead Zone** (`0–128`) and **Outer Range** (`0–128`) tuning for both Left and Right sticks.
  - Axis toggles: **Invert Left/Right Stick X & Y**, **Swap Left & Right Sticks**, and **Swap Left Stick & D-Pad**.
- **Hall Effect Triggers**:
  - Vertical Hall Effect travel gauges with live actuation fill and configurable **Min Threshold (Start)** / **Max Threshold (End)** actuation windows (`0–100%`).
  - Hardware options for **Swap LT and RT (L2 / R2)** and **Trigger Impulse Rumble**.
- **Vibration & Haptics**:
  - Independent intensity sliders and concentric gauges for the **Left (Strong / Low-Freq)** and **Right (Fine / High-Freq)** grip motors (`0–100%`).
  - Separate **Left / Right Trigger Impulse** intensity controls.
- **Fire Ring RGB Lighting**:
  - **Default** and **Custom** mode tabs with live ring preview and 24-zone LED array indicator.
  - Supports **Fire Ring (Dynamic)**, **Tracing RGB (Hotwheel)** with adjustable animation speed (`1–15`), **Custom (24 individual LEDs)**, and **Off**, plus 8 quick color swatches.
  - Applies directly to the controller without needing a full flash sync.
- **6-Axis Motion / Gyro**:
  - Real-time **Gyroscope (`deg/s`)** and **Accelerometer (`g`)** 3-axis sparkline telemetry graphs.
  - Configurable **Sensitivity**, **Dead Zone Compensation**, **Trigger Mode (`Hold` / `Toggle`)**, **Target (`Left Stick` / `Right Stick`)**, and **Activation Key** (`Always On`, `LT/L2`, `RT/R2`, `LB/L1`, `RB/R1`, `L3`, `R3`, `P1–P4`).
- **Device Metadata & Live Diagnostics**:
  - Displays controller model, transport mode, `/dev/hidraw*` node, `VID:PID`, controller & 2.4GHz receiver firmware versions, battery percentage, and config channel status.
  - Built-in **Polling Rate** monitor (`Hz`, median interval `ms`, and `p99 - median` jitter `ms`) and live HID input monitor.

---

## Screenshots

### Button Mapping (Front & Back)
| Front Schematic | Back Paddles & Shoulders |
| :---: | :---: |
| ![Mapping Front](docs/screenshots/mapping-front.png) | ![Mapping Back](docs/screenshots/mapping-back.png) |

### Analog Sticks & Hall Effect Triggers
| TMR Sticks & Dead Zones | Hall Effect Triggers |
| :---: | :---: |
| ![Sticks](docs/screenshots/sticks.png) | ![Triggers](docs/screenshots/triggers.png) |

### Macros & Fire Ring RGB
| Macro Step Sequencer | RGB Rings (24-Zone LED) |
| :---: | :---: |
| ![Macros](docs/screenshots/macros.png) | ![RGB Rings](docs/screenshots/rgb.png) |

### Vibration & 6-Axis Motion
| Haptic Motors & Trigger Impulse | 6-Axis IMU Telemetry & Gyro |
| :---: | :---: |
| ![Vibration](docs/screenshots/vibration.png) | ![Motion](docs/screenshots/motion.png) |

### Onboard Profiles & Device Diagnostics
| Onboard Profile Slots (S1–S3) | Device Metadata & Polling Rate |
| :---: | :---: |
| ![Profiles](docs/screenshots/profiles.png) | ![Device Diagnostics](docs/screenshots/device.png) |

---

## Supported Controllers & Connection Modes

The configurator automatically detects 8BitDo devices (`VID 0x2DC8`) via `/sys/class/hidraw` and selects the highest-priority accessible interface (USB > 2.4GHz Dongle > Bluetooth).

| Model / Mode | VID:PID | Transport | Config Read/Write | Live Input |
| :--- | :---: | :---: | :---: | :---: |
| 8BitDo Ultimate 2 Wireless (USB XInput) | `2dc8:310b` | USB Cable | Yes (`1592`B record) | Yes (`/dev/input/js*`) |
| 8BitDo Ultimate 2 Bluetooth (USB / 2.4GHz) | `2dc8:310b` (`0x600F`/`0x6011`) | USB / 2.4GHz Receiver | Yes (`2768`B record) | Yes (`/dev/input/js*`) |
| 8BitDo Ultimate 2 (2.4GHz Dongle) | `2dc8:6013` | 2.4GHz Receiver | Yes (`1592`B record) | Yes (`/dev/input/js*`) |
| 8BitDo Ultimate 2 (DInput / Wireless) | `2dc8:6012` | Bluetooth / USB | Read-Only / Live | Yes (`/dev/hidraw*`) |
| 8BitDo Ultimate BT (XInput) | `2dc8:3106` | USB / Wireless | Interface-dependent | Yes |
| 8BitDo Ultimate BT (Config) | `2dc8:6007` | Bluetooth / USB | Yes | Yes |
| 8BitDo Ultimate 2.4G | `2dc8:3012` | USB Cable | Yes (report `0x81`) | Yes |
| 8BitDo Ultimate 2.4G Receiver | `2dc8:3013` | 2.4GHz Receiver | Yes (report `0x81`) | Yes |

---

## Getting Started

### Arch Linux (AUR)

Install the prebuilt binary package from the AUR ([`8bitdo-ultimate2-linux-rs-bin`](https://aur.archlinux.org/packages/8bitdo-ultimate2-linux-rs-bin)):

```bash
yay -S 8bitdo-ultimate2-linux-rs-bin
# or with paru:
paru -S 8bitdo-ultimate2-linux-rs-bin
```

The AUR package automatically installs the `ultimate2-gpui` binary, desktop entry, application icons, and `udev` rules for non-root controller access.

### Prerequisites

- **Linux** with Wayland or X11 and a Vulkan/OpenGL-capable GPU (required by GPUI)
- **Rust** toolchain (`1.80+` recommended, edition 2021) via [rustup](https://rustup.rs/)
- Standard Linux GUI build libraries (e.g., `fontconfig`, `libxkbcommon`, `wayland` / `xcb`, Vulkan loader)

### Build & Run

```bash
# Clone the repository
git clone https://github.com/oguzkaganeren/8bitdo-ultimate2-linux-rs.git
cd 8bitdo-ultimate2-linux-rs

# Run in debug mode
cargo run

# Or build an optimized release binary
cargo build --release
./target/release/ultimate2-gpui
```

### Device Permissions Note

The application does **not** install or require any setup script — it directly opens any accessible `/dev/hidraw*` node belonging to your controller.

If your controller is detected but the status badge shows `PERM DENIED` (meaning your Linux distribution restricts `/dev/hidraw*` access to `root`), you can grant your user session access by adding a standard `udev` rule:

```bash
echo 'KERNEL=="hidraw*", ATTRS{idVendor}=="2dc8", MODE="0660", TAG+="uaccess"' | sudo tee /etc/udev/rules.d/99-8bitdo-ultimate2.rules
sudo udevadm control --reload-rules && sudo udevadm trigger
```

Then unplug and reconnect your controller (or click **Rescan** in the top-right corner).

---

## Architecture

```text
src/
├── main.rs              # Application entrypoint & GPUI window setup (1260×780)
├── app.rs               # Root UltimateApp state, 60 Hz input/telemetry loop, HUD rails
├── device.rs            # /sys/class/hidraw discovery, non-blocking I/O, XInput keepalive
├── protocol.rs          # 1592/2768-byte config codec, HID command framing, keycode tables
├── model.rs             # Design tokens, color palette, tab enums, gyro key definitions
└── views/
    ├── mod.rs           # Shared UI primitives (sliders, toggles, micro-headers, vector icons)
    ├── mapping.rs       # Front/Back vector controller schematic & 22-button remapper
    ├── macros.rs        # 4-slot macro step sequencer
    ├── stick.rs         # Dual TMR stick radars, drift readout, dead zones & axis toggles
    ├── trigger.rs       # Hall Effect vertical travel gauges & actuation window controls
    ├── vibration.rs     # Dual grip motor gauges & trigger impulse intensity
    ├── rgb.rs           # Fire Ring / Tracing RGB / 24-LED custom controller
    ├── motion.rs        # 6-axis IMU sparklines & gyro routing settings
    ├── profiles.rs      # 3 onboard profile slot cards & flash sync controls
    └── settings.rs      # Device metadata table, polling rate / jitter monitor & live HID readout
```

---

## Protocol Overview

- **Configuration Record (`1592`B vs `2768`B)**:
  - **Ultimate 2 Wireless (`1592` bytes, `CFG_SIZE`)**: Covers 3 onboard profile slots (`Slot 1–3`), active slot pointer (`cur_slot` at offset `18`), button mapping tables (`224 + 92s`), stick dead zones (`152 + 8s`), trigger ranges (`176 + 8s`), rumble (`116 + 12s`), macros, gyro, and RGB LED sections (`Dynamic` at `1208 + 12s`, `Hotwheel` at `1244 + 16s`, `Custom` 24-LED array at `1292 + 100s`).
  - **Ultimate 2 Bluetooth (`2768` bytes, `CFG_SIZE_U2_BT`)**: Automatically detected via `CMD_INFO` (`0x0100`) model IDs `0x600F` (USB wired) and `0x6011` (2.4GHz receiver). Reverse-engineered directly using **Wireshark (`USBPcap`)** packet captures of the official 8BitDo Ultimate Software V2: core sections (`0..500`, including rumble, sticks, triggers, and button mappings) share the same offsets, while the RGB LED sections are located at **`2384 + 12s`** (`Dynamic`), **`2420 + 16s`** (`Hotwheel` / Tracing RGB), and **`2468 + 100s`** (`Custom` 24-LED array, ending at byte `2768`).
- **Framing**: `64`-byte vendor HID reports (`0x81 0x04` request / `0x02 0x04` reply) transferring payload in `45`-byte chunks (`CHUNK`) with `CRC-16/MODBUS` on payload frames and `CRC = 0x0000` on header-only commands (`CMD_COMMIT`, `CMD_REPORT`, `CMD_SET_THEME`).
- **Fast Partial Writes**: Switching profiles, remapping buttons, and updating RGB themes write only the affected slice with the detected record size (`1592` or `2768`) and commit immediately (`CMD_COMMIT` with key `0x0123`), while **Apply / Sync** writes and commits the full configuration record.

---

## Acknowledgements

- [MiguelSanzBr/8bitdo-ultimate2-linux](https://github.com/MiguelSanzBr/8bitdo-ultimate2-linux) — for reverse-engineering and documenting the 8BitDo Ultimate 2 HID configuration protocol.
- [gpui-kit](https://crates.io/crates/gpui-kit) — for the native Rust GPU-accelerated UI toolkit.
