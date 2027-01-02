# 8BitDo Ultimate 2 Linux Configurator

A native, GPU-accelerated Linux desktop configurator for the **8BitDo Ultimate 2** controller family, built in **Rust** with **[gpui-kit](https://crates.io/crates/gpui-kit)**.

Inspired by the reverse-engineered hardware protocol from [MiguelSanzBr/8bitdo-ultimate2-linux](https://github.com/MiguelSanzBr/8bitdo-ultimate2-linux) and designed with a precision-engineering dark UI, this app brings full onboard profile, button mapping, macro, TMR stick, Hall Effect trigger, vibration, Fire Ring RGB, and 6-axis gyro configuration directly to Linux — without Wine or Windows VMs.

![Button Mapping — Front View](docs/screenshots/mapping-front.png)

---

## Table of Contents

- [Features](#features)
- [CLI, Waybar & Auto-Profile Daemon](#cli-waybar--auto-profile-daemon)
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

- **Automatic Device Discovery, Multi-Controller Switcher & Keepalive**: Scans `/sys/class/hidraw` on startup and periodically in the background across **USB**, **2.4GHz Wireless Dongle**, and **Bluetooth / DInput**. Supports switching between multiple connected 8BitDo controllers directly from the top bar (`DEV 1/2 ⇄`) or the **Device** view, and holds `/dev/input/js*` open so XInput firmware continues servicing configuration requests without stalling.
- **Non-Blocking Async Sync, Auto-Apply & Undo/Redo**: Full flash writes run on a background worker thread so the UI never freezes. Includes an optional **Auto-Apply** toggle, unsaved-change slot-switch confirmation, and 32-level **Undo/Redo** (`Ctrl+Z` / `Ctrl+Y`).
- **Onboard Profiles (`S1` – `S3`), Presets & Unlimited Local Library**: Switch slots from the HUD or **Profiles** view, load built-in genre presets (**FPS Pro**, **Racing Sim**, **Fighting**, **Nintendo A/B**), save/load unlimited local JSON profiles, and run one-click **Full 3-Slot Backup / Restore**.
- **GUI Game Watcher & `systemd --user` Daemon**: Configure per-game auto-profile rules (`rules.json`) directly in the **Profiles** tab — match running processes to any slot, RGB theme, or local library profile, enable **Battery-Reactive RGB** (red alert on low battery), and toggle the background `systemd --user` watcher service with one click.
- **Button Mapping (Front & Back Schematics)**:
  - Interactive vector controller wireframe with orthogonal leader lines for both **Front** (`A/B/X/Y`, `View`, `Menu`, `L3/R3`, D-Pad) and **Back** (`LT/RT`, `LB/RB`, `L4/R4`, `PL/PR`) views.
  - Remap any of the 22 physical inputs to standard buttons, multi-button combos, back paddles (`P1–P5`), `Screenshot`, `Turbo Single`, `Turbo Auto`, or directional stick outputs (`LS`/`RS` directions), with instant hardware write-through.
- **Macro Step Sequencer & Analog Capture**:
  - Up to **4 macros per profile slot** with guided 3-step UI, inline rename, drag-and-drop reordering, and single-macro JSON **Save / Import**.
  - **Live Controller Recording** captures both digital button presses and **analog stick / trigger deflections** (`ANALOG: ON/OFF`), plus per-step Left Stick direction editing in the step inspector.
- **TMR Analog Sticks**:
  - Dual live radar visualizers with real-time **drift percentage**, **radial circularity error (%)**, trail trace, and raw `0–255` coordinates.
  - Independent **Inner Dead Zone** (`0–128`) and **Outer Range** (`0–128`) tuning, plus axis invert and stick/D-pad swap toggles.
- **Hall Effect Triggers**:
  - Vertical Hall Effect travel gauges with live actuation fill and configurable **Min / Max Threshold** actuation windows (`0–100%`), trigger swap, and **Trigger Impulse Rumble**.
- **Vibration & Haptics**:
  - Independent intensity sliders, concentric gauges, and **Test Left / Right / Pulse** hardware buttons for grip motors and trigger impulse.
- **Fire Ring RGB Lighting**:
  - **Default** and **Custom** mode tabs with live ring preview, **#RRGGBB HEX editor**, persistent **Saved Favorite Swatches**, **Mirror Mode**, **Rotate Left/Right**, and quick 24-LED patterns (**Gradient**, **Fill**, **Rainbow**, **Dual-Tone**).
- **6-Axis Motion / Gyro**:
  - Real-time **Gyroscope (`deg/s`)** and **Accelerometer (`g`)** 3-axis sparkline telemetry graphs, sensitivity, dead-zone compensation, trigger mode (`Hold` / `Toggle`), target stick, and activation key.
- **Diagnostics, Chatter Detector, HID Debug Log & Gamepad Nav**:
  - Displays controller metadata, firmware versions, battery percentage (with low-battery desktop notifications), **Polling Rate / Jitter** monitor, **Switch Chatter Detector (`< 30ms`)**, collapsible **HID Protocol Debug Log**, and optional **Gamepad UI Navigation (`LB`/`RB`)**.

---

## CLI, Waybar & Auto-Profile Daemon

The same `ultimate2-gpui` binary works headlessly when CLI flags are passed:

```bash
ultimate2-gpui --list-devices [--json]    # List all discovered 8BitDo controllers
ultimate2-gpui --status [--json]          # Connected controller info & active slot
ultimate2-gpui --battery [--json]         # Waybar / Polybar compatible JSON battery output
ultimate2-gpui --slot <1|2|3>             # Switch active onboard profile slot
ultimate2-gpui --rgb <theme>              # Set LED theme (fire | tracing | custom | off)
ultimate2-gpui --list-presets [--json]    # List built-in genre presets
ultimate2-gpui --preset <1|2|3> <id>      # Apply a built-in preset to a slot and sync
ultimate2-gpui --list-library [--json]    # List saved local library profiles
ultimate2-gpui --library <1|2|3> <name>   # Apply a local library profile to a slot and sync
ultimate2-gpui --save-library <1|2|3> [name]
                                          # Save a controller slot into the local library
ultimate2-gpui --delete-library <name>    # Delete a saved local library profile
ultimate2-gpui --export <1|2|3> <file>    # Export a single profile slot to JSON
ultimate2-gpui --import <1|2|3> <file>    # Import a JSON profile into a slot and sync
ultimate2-gpui --backup <file>            # Backup all 3 slots to JSON
ultimate2-gpui --restore <file>           # Restore all 3 slots from JSON
ultimate2-gpui --init-rules [--force]     # Create ~/.config/ultimate2-gpui/rules.json
ultimate2-gpui --check-rules [file] [--json]
                                          # Validate auto-profile rules.json
ultimate2-gpui --match-rule <process> [file] [--json]
                                          # Test which auto-profile rule matches a process name
ultimate2-gpui --watch [--interval 2]     # Auto-switch profiles & RGB based on running games
```

### Waybar Battery Module Example

```jsonc
"custom/ultimate2": {
  "exec": "ultimate2-gpui --battery --json",
  "return-type": "json",
  "interval": 30,
  "format": "󰊴 {text}",
  "on-click": "ultimate2-gpui"
}
```

### Background Auto-Profile Service (`systemd --user`)

You can toggle the watcher service directly from the **Profiles** tab (`ENABLE DAEMON`), or enable it manually:

```bash
systemctl --user enable --now ultimate2-watch.service
```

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
