//! Headless CLI and game-aware auto-profile watcher for 8BitDo Ultimate 2.
//!
//! Invoked automatically when command-line flags are passed to `ultimate2-gpui`.
//! When run with no arguments, the native GPUI desktop interface launches as usual.

use crate::device::{discover_devices, ControllerConnection, DiscoveredDevice};
use crate::presets::{
    build_preset, delete_library_profile, find_builtin_preset, library_dir, list_library_profiles,
    load_slot_from_library, sanitized_filename_strict, save_slot_to_library, BUILTIN_PRESETS,
};
use crate::protocol::{ConfigRecord, LedTheme, ProfileSlot};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, SystemTime};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    Help,
    Version,
    ListDevices { json: bool },
    Status { json: bool },
    Battery { json: bool },
    SetSlot(usize),
    SetRgb(LedTheme),
    ListPresets { json: bool },
    ApplyPreset { slot: usize, preset_id: String },
    ListLibrary { json: bool },
    ApplyLibrary { slot: usize, name: String },
    SaveLibrary { slot: usize, name: Option<String> },
    DeleteLibrary { name: String },
    ExportSlot { slot: usize, path: PathBuf },
    ImportSlot { slot: usize, path: PathBuf },
    Backup(PathBuf),
    Restore(PathBuf),
    Watch { rules_path: Option<PathBuf>, interval_secs: u64 },
    InitRules { force: bool },
    CheckRules { rules_path: Option<PathBuf>, json: bool },
    MatchRule {
        process: String,
        rules_path: Option<PathBuf>,
        json: bool,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchRule {
    /// Substring matched case-insensitively against running process names/cmdlines.
    pub process: String,
    /// Hardware slot to activate (`1`, `2`, or `3`).
    pub slot: u8,
    /// Optional LED theme (`fire`, `tracing`, `custom`, `off`).
    #[serde(default)]
    pub rgb: Option<String>,
    /// Optional profile name from the local library to flash into `slot` before activating.
    #[serde(default)]
    pub library_profile: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchConfig {
    /// Fallback slot when no watched game is running (`1`, `2`, or `3`).
    #[serde(default = "default_fallback_slot")]
    pub default_slot: u8,
    /// Optional fallback LED theme when no watched game is running.
    #[serde(default)]
    pub default_rgb: Option<String>,
    /// Automatically set Fire Ring RGB to red alert when battery drops below threshold.
    #[serde(default)]
    pub battery_reactive_rgb: bool,
    /// Battery percentage threshold for low-battery RGB alert (default 20%).
    #[serde(default = "default_low_battery_threshold")]
    pub low_battery_threshold: u8,
    /// Ordered list of game/app matching rules (first match wins).
    #[serde(default)]
    pub rules: Vec<WatchRule>,
}

fn default_fallback_slot() -> u8 {
    1
}

fn default_low_battery_threshold() -> u8 {
    20
}

impl Default for WatchConfig {
    fn default() -> Self {
        Self {
            default_slot: 1,
            default_rgb: None,
            battery_reactive_rgb: false,
            low_battery_threshold: 20,
            rules: vec![
                WatchRule {
                    process: "eldenring".to_string(),
                    slot: 1,
                    rgb: Some("fire".to_string()),
                    library_profile: None,
                },
                WatchRule {
                    process: "cyberpunk2077".to_string(),
                    slot: 2,
                    rgb: Some("tracing".to_string()),
                    library_profile: None,
                },
                WatchRule {
                    process: "forza".to_string(),
                    slot: 3,
                    rgb: Some("custom".to_string()),
                    library_profile: None,
                },
            ],
        }
    }
}

pub fn config_root_dir() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("ultimate2-gpui")
}

pub fn default_rules_path() -> PathBuf {
    config_root_dir().join("rules.json")
}

pub fn parse_rgb_theme(s: &str) -> Result<LedTheme, String> {
    match s.trim().to_ascii_lowercase().as_str() {
        "fire" | "dynamic" => Ok(LedTheme::Dynamic),
        "tracing" | "hotwheel" => Ok(LedTheme::Hotwheel),
        "custom" => Ok(LedTheme::Custom),
        "off" => Ok(LedTheme::Off),
        other => Err(format!(
            "Unknown RGB theme '{other}'. Expected one of: fire, tracing, custom, off"
        )),
    }
}

fn parse_slot_arg(s: &str) -> Result<usize, String> {
    match s.trim() {
        "1" | "s1" | "S1" => Ok(0),
        "2" | "s2" | "S2" => Ok(1),
        "3" | "s3" | "S3" => Ok(2),
        other => Err(format!("Invalid slot '{other}'. Expected 1, 2, or 3")),
    }
}

fn parse_json_only_flag(cmd: &str, rest: &[String]) -> Result<bool, String> {
    let mut json = false;
    for arg in rest {
        match arg.as_str() {
            "--json" => json = true,
            other => return Err(format!("Unknown {cmd} option '{other}'")),
        }
    }
    Ok(json)
}

fn ensure_no_extra_args(cmd: &str, rest: &[String]) -> Result<(), String> {
    if let Some(extra) = rest.first() {
        return Err(format!("Unexpected extra argument '{extra}' for {cmd}"));
    }
    Ok(())
}

fn parse_path_arg(cmd: &str, raw: &str) -> Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(format!("File path for {cmd} cannot be empty"));
    }
    Ok(PathBuf::from(trimmed))
}

static ATOMIC_WRITE_SEQ: AtomicU64 = AtomicU64::new(0);

pub(crate) fn write_json_file(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create directory {}: {e}", parent.display()))?;
        }
    }
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file");
    let seq = ATOMIC_WRITE_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_name = format!(".{file_name}.{}.{seq}.tmp", std::process::id());
    let tmp_path = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(tmp_name),
        _ => PathBuf::from(tmp_name),
    };
    if let Err(e) = fs::write(&tmp_path, content) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Failed to write {}: {e}", path.display()));
    }
    if let Err(e) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Failed to save {}: {e}", path.display()));
    }
    Ok(())
}

/// Parse CLI arguments (excluding argv[0]). Returns `Ok(None)` when no args are given (launch GUI).
pub fn parse_args(args: &[String]) -> Result<Option<CliCommand>, String> {
    if args.is_empty() {
        return Ok(None);
    }

    let first = args[0].as_str();

    match first {
        "-h" | "--help" | "help" => Ok(Some(CliCommand::Help)),
        "-V" | "--version" | "version" => Ok(Some(CliCommand::Version)),
        "--list-devices" | "list-devices" => {
            let json = parse_json_only_flag("--list-devices", &args[1..])?;
            Ok(Some(CliCommand::ListDevices { json }))
        }
        "--status" | "status" => {
            let json = parse_json_only_flag("--status", &args[1..])?;
            Ok(Some(CliCommand::Status { json }))
        }
        "--battery" | "battery" => {
            let json = parse_json_only_flag("--battery", &args[1..])?;
            Ok(Some(CliCommand::Battery { json }))
        }
        "--slot" | "slot" => {
            let val = args
                .get(1)
                .ok_or_else(|| "Missing slot number after --slot (expected 1, 2, or 3)".to_string())?;
            ensure_no_extra_args("--slot", &args[2..])?;
            Ok(Some(CliCommand::SetSlot(parse_slot_arg(val)?)))
        }
        "--rgb" | "rgb" => {
            let val = args
                .get(1)
                .ok_or_else(|| "Missing theme after --rgb (fire|tracing|custom|off)".to_string())?;
            ensure_no_extra_args("--rgb", &args[2..])?;
            Ok(Some(CliCommand::SetRgb(parse_rgb_theme(val)?)))
        }
        "--list-presets" | "list-presets" => {
            let json = parse_json_only_flag("--list-presets", &args[1..])?;
            Ok(Some(CliCommand::ListPresets { json }))
        }
        "--preset" | "preset" => {
            let slot_str = args
                .get(1)
                .ok_or_else(|| "Usage: --preset <1|2|3> <fps|racing|fighting|nintendo>".to_string())?;
            let id_str = args
                .get(2)
                .ok_or_else(|| "Usage: --preset <1|2|3> <fps|racing|fighting|nintendo>".to_string())?;
            ensure_no_extra_args("--preset", &args[3..])?;
            let preset = find_builtin_preset(id_str).ok_or_else(|| {
                let valid: Vec<&str> = BUILTIN_PRESETS.iter().map(|p| p.id).collect();
                format!(
                    "Unknown preset '{id_str}'. Expected one of: {}",
                    valid.join(", ")
                )
            })?;
            Ok(Some(CliCommand::ApplyPreset {
                slot: parse_slot_arg(slot_str)?,
                preset_id: preset.id.to_string(),
            }))
        }
        "--list-library" | "list-library" => {
            let json = parse_json_only_flag("--list-library", &args[1..])?;
            Ok(Some(CliCommand::ListLibrary { json }))
        }
        "--library" | "library" => {
            let slot_str = args
                .get(1)
                .ok_or_else(|| "Usage: --library <1|2|3> <profile-name>".to_string())?;
            let name = args
                .get(2)
                .ok_or_else(|| "Usage: --library <1|2|3> <profile-name>".to_string())?;
            ensure_no_extra_args("--library", &args[3..])?;
            let trimmed = name.trim();
            if trimmed.is_empty() {
                return Err("Profile name cannot be empty".to_string());
            }
            Ok(Some(CliCommand::ApplyLibrary {
                slot: parse_slot_arg(slot_str)?,
                name: trimmed.to_string(),
            }))
        }
        "--save-library" | "save-library" => {
            let slot_str = args
                .get(1)
                .ok_or_else(|| "Usage: --save-library <1|2|3> [profile-name]".to_string())?;
            let name = match args.get(2) {
                Some(raw) => {
                    let trimmed = raw.trim();
                    if trimmed.is_empty() {
                        return Err("Profile name cannot be empty".to_string());
                    }
                    Some(trimmed.to_string())
                }
                None => None,
            };
            if args.len() > 3 {
                ensure_no_extra_args("--save-library", &args[3..])?;
            }
            Ok(Some(CliCommand::SaveLibrary {
                slot: parse_slot_arg(slot_str)?,
                name,
            }))
        }
        "--delete-library" | "delete-library" => {
            let name = args
                .get(1)
                .ok_or_else(|| "Usage: --delete-library <profile-name>".to_string())?;
            ensure_no_extra_args("--delete-library", &args[2..])?;
            let trimmed = name.trim();
            if trimmed.is_empty() {
                return Err("Profile name cannot be empty".to_string());
            }
            Ok(Some(CliCommand::DeleteLibrary {
                name: trimmed.to_string(),
            }))
        }
        "--export" | "export" => {
            let slot_str = args
                .get(1)
                .ok_or_else(|| "Usage: --export <1|2|3> <output.json>".to_string())?;
            let path = args
                .get(2)
                .ok_or_else(|| "Usage: --export <1|2|3> <output.json>".to_string())?;
            ensure_no_extra_args("--export", &args[3..])?;
            Ok(Some(CliCommand::ExportSlot {
                slot: parse_slot_arg(slot_str)?,
                path: parse_path_arg("--export", path)?,
            }))
        }
        "--import" | "import" => {
            let slot_str = args
                .get(1)
                .ok_or_else(|| "Usage: --import <1|2|3> <input.json>".to_string())?;
            let path = args
                .get(2)
                .ok_or_else(|| "Usage: --import <1|2|3> <input.json>".to_string())?;
            ensure_no_extra_args("--import", &args[3..])?;
            Ok(Some(CliCommand::ImportSlot {
                slot: parse_slot_arg(slot_str)?,
                path: parse_path_arg("--import", path)?,
            }))
        }
        "--backup" | "backup" => {
            let path = args
                .get(1)
                .ok_or_else(|| "Usage: --backup <backup.json>".to_string())?;
            ensure_no_extra_args("--backup", &args[2..])?;
            Ok(Some(CliCommand::Backup(parse_path_arg("--backup", path)?)))
        }
        "--restore" | "restore" => {
            let path = args
                .get(1)
                .ok_or_else(|| "Usage: --restore <backup.json>".to_string())?;
            ensure_no_extra_args("--restore", &args[2..])?;
            Ok(Some(CliCommand::Restore(parse_path_arg("--restore", path)?)))
        }
        "--init-rules" | "init-rules" => {
            let mut force = false;
            for arg in &args[1..] {
                match arg.as_str() {
                    "--force" | "-f" => force = true,
                    other => return Err(format!("Unknown --init-rules option '{other}'")),
                }
            }
            Ok(Some(CliCommand::InitRules { force }))
        }
        "--check-rules" | "check-rules" => {
            let mut rules_path = None;
            let mut json = false;
            for arg in &args[1..] {
                if arg == "--json" {
                    json = true;
                } else if arg.starts_with('-') {
                    return Err(format!("Unknown --check-rules option '{arg}'"));
                } else if rules_path.is_some() {
                    return Err(format!("Unexpected extra argument '{arg}' for --check-rules"));
                } else {
                    rules_path = Some(parse_path_arg("--check-rules", arg)?);
                }
            }
            Ok(Some(CliCommand::CheckRules { rules_path, json }))
        }
        "--match-rule" | "match-rule" => {
            let raw_proc = args
                .get(1)
                .ok_or_else(|| "Usage: --match-rule <process> [rules.json] [--json]".to_string())?;
            if raw_proc.starts_with('-') {
                return Err("Usage: --match-rule <process> [rules.json] [--json]".to_string());
            }
            let process = raw_proc.trim();
            if process.is_empty() {
                return Err("Process name for --match-rule cannot be empty".to_string());
            }
            let mut rules_path = None;
            let mut json = false;
            for arg in &args[2..] {
                if arg == "--json" {
                    json = true;
                } else if arg.starts_with('-') {
                    return Err(format!("Unknown --match-rule option '{arg}'"));
                } else if rules_path.is_some() {
                    return Err(format!("Unexpected extra argument '{arg}' for --match-rule"));
                } else {
                    rules_path = Some(parse_path_arg("--match-rule", arg)?);
                }
            }
            Ok(Some(CliCommand::MatchRule {
                process: process.to_string(),
                rules_path,
                json,
            }))
        }
        "--watch" | "watch" => {
            let mut rules_path = None;
            let mut interval_secs = 2u64;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--interval" => {
                        let v = args
                            .get(i + 1)
                            .ok_or_else(|| "Missing seconds after --interval".to_string())?;
                        interval_secs = v
                            .parse::<u64>()
                            .map_err(|_| format!("Invalid interval '{v}'"))?
                            .clamp(1, 60);
                        i += 2;
                    }
                    other if !other.starts_with('-') => {
                        if rules_path.is_some() {
                            return Err(format!(
                                "Unexpected extra argument '{other}' for --watch"
                            ));
                        }
                        rules_path = Some(parse_path_arg("--watch", other)?);
                        i += 1;
                    }
                    other => return Err(format!("Unknown --watch option '{other}'")),
                }
            }
            Ok(Some(CliCommand::Watch {
                rules_path,
                interval_secs,
            }))
        }
        other => Err(format!(
            "Unknown argument '{other}'. Run with --help for usage."
        )),
    }
}

pub fn print_help() {
    println!(
        "8BitDo Ultimate 2 Linux Configurator v{}

USAGE:
    ultimate2-gpui                           Launch the desktop GUI
    ultimate2-gpui --list-devices [--json]   List all discovered 8BitDo controllers
    ultimate2-gpui --status [--json]         Show connected controller status
    ultimate2-gpui --battery [--json]        Show battery level (Waybar/Polybar compatible JSON)
    ultimate2-gpui --slot <1|2|3>            Switch active onboard profile slot
    ultimate2-gpui --rgb <theme>             Set LED theme (fire | tracing | custom | off)
    ultimate2-gpui --list-presets [--json]   List built-in genre presets
    ultimate2-gpui --preset <1|2|3> <id>     Apply a built-in preset to a slot and sync
    ultimate2-gpui --list-library [--json]   List saved local library profiles
    ultimate2-gpui --library <1|2|3> <name>  Apply a local library profile to a slot and sync
    ultimate2-gpui --save-library <1|2|3> [name]
                                             Save a controller slot into the local library
    ultimate2-gpui --delete-library <name>   Delete a saved local library profile
    ultimate2-gpui --export <1|2|3> <file>   Export a single profile slot to JSON
    ultimate2-gpui --import <1|2|3> <file>   Import a JSON profile into a slot and sync
    ultimate2-gpui --backup <file>           Backup full controller config (all 3 slots) to JSON
    ultimate2-gpui --restore <file>          Restore full controller config from JSON
    ultimate2-gpui --init-rules [--force]    Create example auto-profile rules.json
    ultimate2-gpui --check-rules [file] [--json]
                                             Validate auto-profile rules.json
    ultimate2-gpui --match-rule <process> [file] [--json]
                                             Test which auto-profile rule matches a process name
    ultimate2-gpui --watch [rules.json] [--interval <sec>]
                                             Auto-switch profile slot based on running games",
        env!("CARGO_PKG_VERSION")
    );
}

fn read_running_process_strings() -> Vec<String> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir("/proc") else {
        return out;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if !name_str.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let p = entry.path();
        if let Ok(comm) = fs::read_to_string(p.join("comm")) {
            let trimmed = comm.trim();
            if !trimmed.is_empty() {
                out.push(trimmed.to_ascii_lowercase());
            }
        }
        if let Ok(raw_cmd) = fs::read(p.join("cmdline")) {
            if !raw_cmd.is_empty() {
                let cmd = String::from_utf8_lossy(&raw_cmd)
                    .replace('\0', " ")
                    .to_ascii_lowercase();
                if !cmd.trim().is_empty() {
                    out.push(cmd);
                }
            }
        }
    }
    out
}

/// Pure matcher exposed for unit testing.
pub fn match_watch_rule<'a>(cfg: &'a WatchConfig, processes: &[String]) -> Option<&'a WatchRule> {
    for rule in &cfg.rules {
        let needle = rule.process.trim().to_ascii_lowercase();
        if needle.is_empty() {
            continue;
        }
        if processes
            .iter()
            .any(|p| p.to_ascii_lowercase().contains(&needle))
        {
            return Some(rule);
        }
    }
    None
}

pub fn load_or_default_watch_config() -> WatchConfig {
    let path = default_rules_path();
    fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn save_watch_config(cfg: &WatchConfig) -> Result<PathBuf, String> {
    let path = default_rules_path();
    let json = serde_json::to_string_pretty(cfg).map_err(|e| format!("Serialize error: {e}"))?;
    write_json_file(&path, &json)?;
    Ok(path)
}

/// Returns deduplicated running process names (filtered to likely user/game processes).
pub fn list_running_user_processes() -> Vec<String> {
    let mut set = BTreeSet::new();
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if !name_str.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        if let Ok(comm) = fs::read_to_string(entry.path().join("comm")) {
            let trimmed = comm.trim();
            if !trimmed.is_empty()
                && !trimmed.starts_with("kworker")
                && !trimmed.starts_with("ksoftirq")
                && !trimmed.starts_with("rcu_")
                && !trimmed.starts_with("migration")
                && !trimmed.starts_with("systemd")
                && trimmed != "ultimate2-gpui"
            {
                set.insert(trimmed.to_string());
            }
        }
    }
    set.into_iter().collect()
}

pub fn systemd_watch_service_active() -> bool {
    Command::new("systemctl")
        .args(["--user", "is-active", "--quiet", "ultimate2-watch.service"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn format_systemd_exec_start(exe: &Path) -> String {
    let raw = exe.to_string_lossy();
    let escaped = raw.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\" --watch")
}

pub fn set_systemd_watch_service(enable: bool) -> Result<String, String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "HOME not set".to_string())?;
    let unit_dir = home.join(".config/systemd/user");
    let unit_path = unit_dir.join("ultimate2-watch.service");

    if enable {
        fs::create_dir_all(&unit_dir).map_err(|e| format!("mkdir failed: {e}"))?;
        let exe = std::env::current_exe()
            .unwrap_or_else(|_| PathBuf::from("/usr/bin/ultimate2-gpui"));
        let exec_start = format_systemd_exec_start(&exe);
        let unit = format!(
            "[Unit]\n\
             Description=8BitDo Ultimate 2 Auto-Profile Watcher\n\
             After=graphical-session.target\n\n\
             [Service]\n\
             Type=simple\n\
             ExecStart={exec_start}\n\
             Restart=on-failure\n\
             RestartSec=3\n\n\
             [Install]\n\
             WantedBy=default.target\n"
        );
        fs::write(&unit_path, unit).map_err(|e| format!("Write unit failed: {e}"))?;
        let _ = Command::new("systemctl")
            .args(["--user", "daemon-reload"])
            .status();
        let st = Command::new("systemctl")
            .args(["--user", "enable", "--now", "ultimate2-watch.service"])
            .status()
            .map_err(|e| format!("systemctl failed: {e}"))?;
        if st.success() {
            Ok("Auto-profile systemd service enabled & started".to_string())
        } else {
            Err("systemctl --user enable failed (is systemd user session running?)".to_string())
        }
    } else {
        let st = Command::new("systemctl")
            .args(["--user", "disable", "--now", "ultimate2-watch.service"])
            .status()
            .map_err(|e| format!("systemctl failed: {e}"))?;
        if st.success() {
            Ok("Auto-profile systemd service stopped & disabled".to_string())
        } else {
            Err("systemctl --user disable failed".to_string())
        }
    }
}

fn load_watch_config(path: &Path) -> Result<WatchConfig, String> {
    let text = fs::read_to_string(path).map_err(|e| {
        format!(
            "Failed to read rules file '{}': {e}\nTip: run `ultimate2-gpui --init-rules` to create a template.",
            path.display()
        )
    })?;
    serde_json::from_str(&text)
        .map_err(|e| format!("Invalid JSON in '{}': {e}", path.display()))
}

pub fn validate_watch_config(cfg: &WatchConfig) -> Vec<String> {
    validate_watch_config_in_dir(cfg, &library_dir())
}

fn validate_watch_config_in_dir(cfg: &WatchConfig, lib_dir: &Path) -> Vec<String> {
    let mut issues = Vec::new();
    if !(1..=3).contains(&cfg.default_slot) {
        issues.push(format!(
            "default_slot is {} (expected 1, 2, or 3)",
            cfg.default_slot
        ));
    }
    if let Some(ref rgb) = cfg.default_rgb {
        if let Err(e) = parse_rgb_theme(rgb) {
            issues.push(format!("default_rgb: {e}"));
        }
    }
    if cfg.battery_reactive_rgb && !(5..=50).contains(&cfg.low_battery_threshold) {
        issues.push(format!(
            "low_battery_threshold is {}% (will be clamped to 5..=50%)",
            cfg.low_battery_threshold
        ));
    }
    let mut seen_processes: BTreeSet<String> = BTreeSet::new();
    for (idx, rule) in cfg.rules.iter().enumerate() {
        let num = idx + 1;
        let proc_name = rule.process.trim();
        if proc_name.is_empty() {
            issues.push(format!("Rule #{num}: empty process matcher"));
        } else {
            let normalized = proc_name.to_ascii_lowercase();
            if !seen_processes.insert(normalized) {
                issues.push(format!(
                    "Rule #{num} ('{proc_name}'): duplicate process matcher (shadowed by an earlier rule)"
                ));
            }
        }
        if !(1..=3).contains(&rule.slot) {
            issues.push(format!(
                "Rule #{num} ('{proc_name}'): invalid slot {} (expected 1, 2, or 3)",
                rule.slot
            ));
        }
        if let Some(ref rgb) = rule.rgb {
            if let Err(e) = parse_rgb_theme(rgb) {
                issues.push(format!("Rule #{num} ('{proc_name}'): {e}"));
            }
        }
        if let Some(ref lib) = rule.library_profile {
            let lib_trimmed = lib.trim();
            if lib_trimmed.is_empty() {
                issues.push(format!(
                    "Rule #{num} ('{proc_name}'): empty library_profile name"
                ));
            } else {
                match resolve_library_profile_path(lib_dir, lib_trimmed) {
                    Ok(lib_path) => {
                        if let Err(e) = load_slot_from_library(&lib_path) {
                            issues.push(format!(
                                "Rule #{num} ('{proc_name}'): library profile '{lib_trimmed}' is invalid ({e})"
                            ));
                        }
                    }
                    Err(e) => {
                        issues.push(format!("Rule #{num} ('{proc_name}'): {e}"));
                    }
                }
            }
        }
    }
    issues
}

fn run_check_rules(rules_path: Option<PathBuf>, as_json: bool) -> i32 {
    let path = rules_path.unwrap_or_else(default_rules_path);
    let cfg = match load_watch_config(&path) {
        Ok(c) => c,
        Err(e) => {
            if as_json {
                let payload = serde_json::json!({
                    "path": path.display().to_string(),
                    "valid": false,
                    "error": e,
                });
                println!(
                    "{}",
                    serde_json::to_string_pretty(&payload).unwrap_or_default()
                );
            } else {
                eprintln!("{e}");
            }
            return 1;
        }
    };
    let issues = validate_watch_config(&cfg);
    if as_json {
        let payload = serde_json::json!({
            "path": path.display().to_string(),
            "valid": issues.is_empty(),
            "rule_count": cfg.rules.len(),
            "issues": issues,
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&payload).unwrap_or_default()
        );
        return if issues.is_empty() { 0 } else { 1 };
    }
    if issues.is_empty() {
        println!(
            "Rules file {} is valid ({} rule(s)).",
            path.display(),
            cfg.rules.len()
        );
        0
    } else {
        eprintln!(
            "Found {} issue(s) in {}:",
            issues.len(),
            path.display()
        );
        for issue in issues {
            eprintln!("  - {issue}");
        }
        1
    }
}

fn format_rule_match(cfg: &WatchConfig, process: &str, rules_path: &Path, as_json: bool) -> String {
    let needle = process.to_ascii_lowercase();
    let matched = cfg.rules.iter().enumerate().find(|(_, rule)| {
        let pattern = rule.process.trim().to_ascii_lowercase();
        !pattern.is_empty() && needle.contains(&pattern)
    });
    let (is_matched, rule_index, rule_pattern, slot, rgb, library_profile) = match matched {
        Some((idx, rule)) => (
            true,
            Some(idx + 1),
            Some(rule.process.clone()),
            rule.slot.clamp(1, 3),
            rule.rgb.clone(),
            rule.library_profile.clone(),
        ),
        None => (
            false,
            None,
            None,
            cfg.default_slot.clamp(1, 3),
            cfg.default_rgb.clone(),
            None,
        ),
    };

    if as_json {
        let payload = serde_json::json!({
            "query": process,
            "rules_path": rules_path.display().to_string(),
            "matched": is_matched,
            "rule_index": rule_index,
            "rule_process": rule_pattern,
            "slot": slot,
            "rgb": rgb,
            "library_profile": library_profile,
        });
        return serde_json::to_string_pretty(&payload).unwrap_or_default();
    }

    let mut lines = Vec::new();
    if let (Some(idx), Some(pattern)) = (rule_index, rule_pattern) {
        lines.push(format!("Matched rule #{idx} ('{pattern}') for '{process}'"));
    } else {
        lines.push(format!("No rule matched '{process}' (using default fallback)"));
    }
    lines.push(format!("  Slot:    S{slot}"));
    if let Some(theme) = rgb {
        lines.push(format!("  RGB:     {theme}"));
    }
    if let Some(lib) = library_profile {
        lines.push(format!("  Library: {lib}"));
    }
    lines.join("\n")
}

fn run_match_rule(process: &str, rules_path: Option<PathBuf>, as_json: bool) -> i32 {
    let path = rules_path.unwrap_or_else(default_rules_path);
    let cfg = match load_watch_config(&path) {
        Ok(c) => c,
        Err(e) => {
            if as_json {
                let payload = serde_json::json!({
                    "query": process,
                    "rules_path": path.display().to_string(),
                    "error": e,
                });
                println!(
                    "{}",
                    serde_json::to_string_pretty(&payload).unwrap_or_default()
                );
            } else {
                eprintln!("{e}");
            }
            return 1;
        }
    };
    println!("{}", format_rule_match(&cfg, process, &path, as_json));
    0
}

fn init_rules_at(path: &Path, force: bool) -> Result<(), String> {
    if path.exists() && !force {
        return Err(format!(
            "Rules file already exists at {}. Pass --force to overwrite.",
            path.display()
        ));
    }
    let sample = WatchConfig::default();
    let json = serde_json::to_string_pretty(&sample)
        .map_err(|e| format!("Failed to serialize rules: {e}"))?;
    write_json_file(path, &json)
}

pub fn run(cmd: CliCommand) -> i32 {
    match cmd {
        CliCommand::Help => {
            print_help();
            0
        }
        CliCommand::Version => {
            println!("ultimate2-gpui {}", env!("CARGO_PKG_VERSION"));
            0
        }
        CliCommand::InitRules { force } => {
            let path = default_rules_path();
            match init_rules_at(&path, force) {
                Ok(()) => {
                    println!("Created example auto-profile rules at {}", path.display());
                    0
                }
                Err(e) => {
                    eprintln!("{e}");
                    1
                }
            }
        }
        CliCommand::CheckRules { rules_path, json } => run_check_rules(rules_path, json),
        CliCommand::MatchRule {
            process,
            rules_path,
            json,
        } => run_match_rule(&process, rules_path, json),
        CliCommand::ListDevices { json } => run_list_devices(json),
        CliCommand::Status { json } => run_status(json),
        CliCommand::Battery { json } => run_battery(json),
        CliCommand::SetSlot(slot) => run_set_slot(slot),
        CliCommand::SetRgb(theme) => run_set_rgb(theme),
        CliCommand::ListPresets { json } => run_list_presets(json),
        CliCommand::ApplyPreset { slot, preset_id } => run_apply_preset(slot, &preset_id),
        CliCommand::ListLibrary { json } => run_list_library(json),
        CliCommand::ApplyLibrary { slot, name } => run_apply_library(slot, &name),
        CliCommand::SaveLibrary { slot, name } => run_save_library(slot, name.as_deref()),
        CliCommand::DeleteLibrary { name } => run_delete_library(&name),
        CliCommand::ExportSlot { slot, path } => run_export_slot(slot, &path),
        CliCommand::ImportSlot { slot, path } => run_import_slot(slot, &path),
        CliCommand::Backup(path) => run_backup(&path),
        CliCommand::Restore(path) => run_restore(&path),
        CliCommand::Watch {
            rules_path,
            interval_secs,
        } => run_watch(rules_path, interval_secs),
    }
}

fn format_discovered_devices(devices: &[DiscoveredDevice], as_json: bool) -> String {
    if as_json {
        let items: Vec<_> = devices
            .iter()
            .enumerate()
            .map(|(idx, d)| {
                serde_json::json!({
                    "index": idx + 1,
                    "name": d.name,
                    "vid": format!("0x{:04x}", d.vid),
                    "pid": format!("0x{:04x}", d.pid),
                    "transport": d.transport.short_label(),
                    "hidraw_path": d.hidraw_path.display().to_string(),
                    "js_path": d.js_path.as_ref().map(|p| p.display().to_string()),
                    "event_path": d.event_path.as_ref().map(|p| p.display().to_string()),
                    "has_config_channel": d.has_config_channel,
                    "permission_denied": d.permission_denied,
                })
            })
            .collect();
        return serde_json::to_string_pretty(&items).unwrap_or_else(|_| "[]".to_string());
    }
    if devices.is_empty() {
        return "No 8BitDo controllers discovered.".to_string();
    }
    let mut lines = Vec::with_capacity(devices.len());
    for (idx, d) in devices.iter().enumerate() {
        let access = if d.permission_denied {
            "PERM DENIED"
        } else if d.has_config_channel {
            "read/write"
        } else {
            "read-only"
        };
        lines.push(format!(
            "#{:<2} {:<38} {:04x}:{:04x}  {:<4}  {:<13}  [{}]",
            idx + 1,
            d.name,
            d.vid,
            d.pid,
            d.transport.short_label(),
            d.hidraw_path.display(),
            access,
        ));
    }
    lines.join("\n")
}

fn run_list_devices(as_json: bool) -> i32 {
    let devices = discover_devices();
    println!("{}", format_discovered_devices(&devices, as_json));
    0
}

fn run_status(as_json: bool) -> i32 {
    let devices = discover_devices();
    let Some(mut conn) = ControllerConnection::auto_connect() else {
        if as_json {
            let payload = serde_json::json!({
                "connected": false,
                "discovered_count": devices.len(),
                "permission_denied": devices.iter().any(|d| d.permission_denied),
            });
            println!("{payload}");
        } else if devices.iter().any(|d| d.permission_denied) {
            eprintln!("Controller detected but /dev/hidraw permission denied (check udev rules).");
        } else {
            println!("No 8BitDo Ultimate 2 controller connected.");
        }
        return 1;
    };

    let cfg = conn
        .read_config()
        .and_then(|raw| ConfigRecord::decode(&raw));
    let theme = conn.get_led_theme().or_else(|| cfg.as_ref().map(|c| c.active_theme));
    let cur_slot = cfg.as_ref().map(|c| c.cur_slot as usize + 1);
    let slot_name = cfg
        .as_ref()
        .map(|c| c.slots[(c.cur_slot as usize).min(2)].name.clone());

    if as_json {
        let payload = serde_json::json!({
            "connected": true,
            "model": conn.info.model_name,
            "transport": conn.info.transport.short_label(),
            "device_path": conn.info.device_path,
            "pid": format!("0x{:04x}", conn.info.pid),
            "firmware": conn.info.firmware,
            "dongle_firmware": conn.info.dongle_firmware,
            "battery": conn.info.battery,
            "can_write_config": conn.info.can_write_config,
            "active_slot": cur_slot,
            "active_slot_name": slot_name,
            "rgb_theme": theme.map(|t| t.label()),
        });
        println!("{}", serde_json::to_string_pretty(&payload).unwrap_or_default());
    } else {
        println!("Model:      {}", conn.info.model_name);
        println!("Transport:  {}", conn.info.transport.label());
        println!("Device:     {} (PID 0x{:04x})", conn.info.device_path, conn.info.pid);
        println!("Firmware:   {}", conn.info.firmware);
        if let Some(ref dfw) = conn.info.dongle_firmware {
            println!("Dongle FW:  {dfw}");
        }
        if let Some(bat) = conn.info.battery {
            println!("Battery:    {bat}%");
        }
        if let Some(slot) = cur_slot {
            println!(
                "Slot:       S{slot} ({})",
                slot_name.as_deref().unwrap_or("—")
            );
        }
        if let Some(t) = theme {
            println!("RGB Theme:  {}", t.label());
        }
    }
    0
}

fn run_battery(as_json: bool) -> i32 {
    let Some(mut conn) = ControllerConnection::auto_connect() else {
        if as_json {
            let payload = serde_json::json!({
                "text": "—",
                "percentage": 0,
                "tooltip": "8BitDo Ultimate 2: Disconnected",
                "class": "disconnected",
            });
            println!("{payload}");
        } else {
            println!("disconnected");
        }
        return 1;
    };

    if conn.info.battery.is_none() {
        let _ = conn.refresh_battery();
    }
    // Poll briefly so DInput battery byte is populated if available
    for _ in 0..5 {
        if conn.info.battery.is_some() {
            break;
        }
        conn.poll_live_input();
        thread::sleep(Duration::from_millis(20));
    }

    let bat = conn.info.battery;
    if as_json {
        let (text, pct, class) = match bat {
            Some(b) if b <= 15 => (format!("{b}%"), b, "critical"),
            Some(b) if b <= 30 => (format!("{b}%"), b, "warning"),
            Some(b) => (format!("{b}%"), b, "good"),
            None => ("USB".to_string(), 100, "wired"),
        };
        let tooltip = match bat {
            Some(b) => format!(
                "{} ({}) — {}%",
                conn.info.model_name,
                conn.info.transport.short_label(),
                b
            ),
            None => format!(
                "{} ({}) — Battery N/A",
                conn.info.model_name,
                conn.info.transport.short_label()
            ),
        };
        let payload = serde_json::json!({
            "text": text,
            "percentage": pct,
            "tooltip": tooltip,
            "class": class,
        });
        println!("{payload}");
    } else if let Some(b) = bat {
        println!("{b}%");
    } else {
        println!("unknown");
    }
    0
}

fn run_set_slot(slot: usize) -> i32 {
    let Some(mut conn) = ControllerConnection::auto_connect() else {
        eprintln!("No 8BitDo Ultimate 2 controller connected.");
        return 1;
    };
    if !conn.info.can_write_config {
        eprintln!("Connected controller is read-only ({}).", conn.info.model_name);
        return 1;
    }
    match conn.switch_profile(slot) {
        Ok(()) => {
            println!("Switched active profile to S{}", slot + 1);
            0
        }
        Err(e) => {
            eprintln!("Failed to switch profile: {e}");
            1
        }
    }
}

fn run_set_rgb(theme: LedTheme) -> i32 {
    let Some(mut conn) = ControllerConnection::auto_connect() else {
        eprintln!("No 8BitDo Ultimate 2 controller connected.");
        return 1;
    };
    if !conn.info.can_write_config {
        eprintln!("Connected controller is read-only ({}).", conn.info.model_name);
        return 1;
    }
    match conn.set_led_theme(theme) {
        Ok(()) => {
            println!("Set RGB theme to {}", theme.label());
            0
        }
        Err(e) => {
            eprintln!("Failed to set RGB theme: {e}");
            1
        }
    }
}

fn run_list_presets(as_json: bool) -> i32 {
    if as_json {
        let items: Vec<_> = BUILTIN_PRESETS
            .iter()
            .map(|p| {
                serde_json::json!({
                    "id": p.id,
                    "label": p.label,
                    "summary": p.summary,
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&items).unwrap_or_else(|_| "[]".to_string())
        );
        return 0;
    }
    for preset in BUILTIN_PRESETS {
        println!("{:<10} {} — {}", preset.id, preset.label, preset.summary);
    }
    0
}

fn apply_slot_to_raw_config(
    raw: Option<&[u8]>,
    slot: usize,
    profile: ProfileSlot,
    cfg_size: usize,
) -> Result<(ConfigRecord, Vec<u8>), String> {
    let raw_bytes =
        raw.ok_or_else(|| "Failed to read existing configuration from controller.".to_string())?;
    let mut cfg = ConfigRecord::decode(raw_bytes)
        .ok_or_else(|| "Failed to decode existing controller configuration.".to_string())?;
    cfg.slots[slot.min(2)] = profile;
    let encoded = cfg.encode_with_size(Some(raw_bytes), cfg_size);
    Ok((cfg, encoded))
}

fn run_apply_preset(slot: usize, preset_id: &str) -> i32 {
    let Some(preset) = find_builtin_preset(preset_id) else {
        eprintln!("Unknown preset '{preset_id}'.");
        return 1;
    };
    let Some(mut conn) = ControllerConnection::auto_connect() else {
        eprintln!("No 8BitDo Ultimate 2 controller connected.");
        return 1;
    };
    if !conn.info.can_write_config {
        eprintln!("Connected controller is read-only ({}).", conn.info.model_name);
        return 1;
    }
    let raw = conn.read_config();
    let (_, encoded) = match apply_slot_to_raw_config(
        raw.as_deref(),
        slot,
        build_preset(preset.id),
        conn.cfg_size,
    ) {
        Ok(res) => res,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    if let Err(e) = conn.write_config(&encoded) {
        eprintln!("Failed to write preset to controller: {e}");
        return 1;
    }
    println!("Applied preset '{}' ({}) to S{} and synced to controller", preset.id, preset.label, slot + 1);
    0
}

fn resolve_library_profile_path(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("Profile name cannot be empty.".to_string());
    }
    if let Some(stem) = sanitized_filename_strict(trimmed) {
        let direct = dir.join(format!("{stem}.json"));
        if direct.exists() {
            return Ok(direct);
        }
    }
    if let Ok(entries) = fs::read_dir(dir) {
        let mut paths: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
            .collect();
        paths.sort();
        for path in paths {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                if stem.eq_ignore_ascii_case(trimmed) {
                    return Ok(path);
                }
            }
            if let Ok(slot) = load_slot_from_library(&path) {
                if slot.name.trim().eq_ignore_ascii_case(trimmed) {
                    return Ok(path);
                }
            }
        }
    }
    Err(format!(
        "Library profile '{}' not found in {}",
        trimmed,
        dir.display()
    ))
}

fn run_list_library(as_json: bool) -> i32 {
    let entries = list_library_profiles();
    if as_json {
        let items: Vec<_> = entries
            .iter()
            .map(|e| {
                let id = e
                    .path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default();
                serde_json::json!({
                    "id": id,
                    "name": e.name,
                    "path": e.path.display().to_string(),
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&items).unwrap_or_else(|_| "[]".to_string())
        );
        return 0;
    }
    if entries.is_empty() {
        println!(
            "No local library profiles found in {}",
            library_dir().display()
        );
        return 0;
    }
    for entry in entries {
        let stem = entry
            .path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("profile");
        println!("{:<24} {} ({})", stem, entry.name, entry.path.display());
    }
    0
}

fn run_apply_library(slot: usize, name: &str) -> i32 {
    let path = match resolve_library_profile_path(&library_dir(), name) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let profile = match load_slot_from_library(&path) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("Failed to load library profile {}: {e}", path.display());
            return 1;
        }
    };
    let Some(mut conn) = ControllerConnection::auto_connect() else {
        eprintln!("No 8BitDo Ultimate 2 controller connected.");
        return 1;
    };
    if !conn.info.can_write_config {
        eprintln!("Connected controller is read-only ({}).", conn.info.model_name);
        return 1;
    }
    let raw = conn.read_config();
    let display_name = if profile.name.trim().is_empty() {
        name.to_string()
    } else {
        profile.name.clone()
    };
    let target = slot.min(2);
    let (cfg, encoded) = match apply_slot_to_raw_config(raw.as_deref(), target, profile, conn.cfg_size)
    {
        Ok(res) => res,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    if let Err(e) = conn.write_config(&encoded) {
        eprintln!("Failed to write library profile to controller: {e}");
        return 1;
    }
    if let Err(e) = conn.save_slot_macros(&cfg.slots[target]) {
        eprintln!("Failed to write macros for library profile to controller: {e}");
        return 1;
    }
    println!(
        "Applied library profile '{}' to S{} and synced to controller",
        display_name,
        target + 1
    );
    0
}

fn run_save_library(slot: usize, name: Option<&str>) -> i32 {
    let Some(mut conn) = ControllerConnection::auto_connect() else {
        eprintln!("No 8BitDo Ultimate 2 controller connected.");
        return 1;
    };
    let Some(raw) = conn.read_config() else {
        eprintln!("Failed to read configuration from controller.");
        return 1;
    };
    let Some(mut cfg) = ConfigRecord::decode(&raw) else {
        eprintln!("Failed to decode controller configuration.");
        return 1;
    };
    conn.load_all_macros(&mut cfg);
    let mut profile = cfg.slots[slot.min(2)].clone();
    if let Some(override_name) = name {
        profile.name = override_name.to_string();
    }
    match save_slot_to_library(&profile) {
        Ok(path) => {
            println!(
                "Saved S{} ('{}') to local library at {}",
                slot + 1,
                profile.name,
                path.display()
            );
            0
        }
        Err(e) => {
            eprintln!("Failed to save library profile: {e}");
            1
        }
    }
}

fn delete_library_profile_in_dir(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let path = resolve_library_profile_path(dir, name)?;
    delete_library_profile(&path)?;
    Ok(path)
}

fn run_delete_library(name: &str) -> i32 {
    match delete_library_profile_in_dir(&library_dir(), name) {
        Ok(path) => {
            println!("Deleted library profile '{}' ({})", name, path.display());
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

fn run_export_slot(slot: usize, path: &Path) -> i32 {
    let Some(mut conn) = ControllerConnection::auto_connect() else {
        eprintln!("No 8BitDo Ultimate 2 controller connected.");
        return 1;
    };
    let Some(raw) = conn.read_config() else {
        eprintln!("Failed to read configuration from controller.");
        return 1;
    };
    let Some(mut cfg) = ConfigRecord::decode(&raw) else {
        eprintln!("Failed to decode controller configuration.");
        return 1;
    };
    conn.load_all_macros(&mut cfg);
    let json = match cfg.slots[slot.min(2)].to_json_pretty() {
        Ok(j) => j,
        Err(e) => {
            eprintln!("Serialization error: {e}");
            return 1;
        }
    };
    if let Err(e) = write_json_file(path, &json) {
        eprintln!("{e}");
        return 1;
    }
    println!("Exported S{} to {}", slot + 1, path.display());
    0
}

fn run_import_slot(slot: usize, path: &Path) -> i32 {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("Failed to read {}: {e}", path.display());
            return 1;
        }
    };
    let imported = match ProfileSlot::from_json(&text) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("Invalid profile JSON: {e}");
            return 1;
        }
    };
    let Some(mut conn) = ControllerConnection::auto_connect() else {
        eprintln!("No 8BitDo Ultimate 2 controller connected.");
        return 1;
    };
    if !conn.info.can_write_config {
        eprintln!("Connected controller is read-only.");
        return 1;
    }
    let raw = conn.read_config();
    let target = slot.min(2);
    let (cfg, encoded) =
        match apply_slot_to_raw_config(raw.as_deref(), target, imported, conn.cfg_size) {
            Ok(res) => res,
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        };
    if let Err(e) = conn.write_config(&encoded) {
        eprintln!("Failed to write config: {e}");
        return 1;
    }
    if let Err(e) = conn.save_slot_macros(&cfg.slots[target]) {
        eprintln!("Failed to write slot macros: {e}");
        return 1;
    }
    println!("Imported {} into S{} and synced to controller", path.display(), target + 1);
    0
}

fn run_backup(path: &Path) -> i32 {
    let Some(mut conn) = ControllerConnection::auto_connect() else {
        eprintln!("No 8BitDo Ultimate 2 controller connected.");
        return 1;
    };
    let Some(raw) = conn.read_config() else {
        eprintln!("Failed to read configuration from controller.");
        return 1;
    };
    let Some(mut cfg) = ConfigRecord::decode(&raw) else {
        eprintln!("Failed to decode controller configuration.");
        return 1;
    };
    conn.load_all_macros(&mut cfg);
    match cfg.to_json_pretty() {
        Ok(json) => match write_json_file(path, &json) {
            Ok(()) => {
                println!("Backed up all 3 slots to {}", path.display());
                0
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        },
        Err(e) => {
            eprintln!("Serialization error: {e}");
            1
        }
    }
}

fn run_restore(path: &Path) -> i32 {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("Failed to read {}: {e}", path.display());
            return 1;
        }
    };
    let cfg = match ConfigRecord::from_json(&text) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Invalid backup JSON: {e}");
            return 1;
        }
    };
    let Some(mut conn) = ControllerConnection::auto_connect() else {
        eprintln!("No 8BitDo Ultimate 2 controller connected.");
        return 1;
    };
    if !conn.info.can_write_config {
        eprintln!("Connected controller is read-only.");
        return 1;
    }
    let base = conn.read_config();
    let encoded = cfg.encode_with_size(base.as_deref(), conn.cfg_size);
    if let Err(e) = conn.write_config(&encoded) {
        eprintln!("Failed to restore config: {e}");
        return 1;
    }
    let _ = conn.save_all_macros(&cfg);
    println!("Restored full controller configuration from {}", path.display());
    0
}

fn file_mtime(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).ok().and_then(|m| m.modified().ok())
}

/// Checks whether `path` has a newer modification time than `last_mtime` and reloads it if so.
/// Returns `None` if unchanged, `Some(Ok(cfg))` on reload, or `Some(Err(msg))` if reload failed.
fn reload_watch_config_if_changed(
    path: &Path,
    last_mtime: &mut Option<SystemTime>,
) -> Option<Result<WatchConfig, String>> {
    let mtime = file_mtime(path)?;
    if *last_mtime == Some(mtime) {
        return None;
    }
    *last_mtime = Some(mtime);
    Some(load_watch_config(path))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BatteryAlertAction {
    None,
    ActivateRed,
    Restore(LedTheme),
    ClearNoRestore,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct BatteryAlertState {
    active: bool,
    saved_theme: Option<LedTheme>,
}

impl BatteryAlertState {
    fn reset(&mut self) {
        self.active = false;
        self.saved_theme = None;
    }

    fn should_apply_rule_rgb(&self) -> bool {
        !self.active
    }

    fn record_rule_theme(&mut self, theme: Option<LedTheme>) {
        if let Some(t) = theme {
            self.saved_theme = Some(t);
        }
    }

    fn disable(&mut self) -> BatteryAlertAction {
        if !self.active {
            return BatteryAlertAction::None;
        }
        self.active = false;
        match self.saved_theme.take() {
            Some(theme) => BatteryAlertAction::Restore(theme),
            None => BatteryAlertAction::ClearNoRestore,
        }
    }

    fn evaluate<F>(
        &mut self,
        battery: u8,
        threshold: u8,
        fallback_theme: F,
    ) -> BatteryAlertAction
    where
        F: FnOnce() -> Option<LedTheme>,
    {
        let thresh = threshold.clamp(5, 50);
        if battery <= thresh && !self.active {
            if self.saved_theme.is_none() {
                self.saved_theme = fallback_theme();
            }
            self.active = true;
            BatteryAlertAction::ActivateRed
        } else if battery > thresh.saturating_add(5) && self.active {
            self.active = false;
            match self.saved_theme.take() {
                Some(theme) => BatteryAlertAction::Restore(theme),
                None => BatteryAlertAction::ClearNoRestore,
            }
        } else {
            BatteryAlertAction::None
        }
    }
}

fn run_watch(rules_path: Option<PathBuf>, interval_secs: u64) -> i32 {
    let path = rules_path.unwrap_or_else(default_rules_path);
    let mut cfg = match load_watch_config(&path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let mut last_mtime = file_mtime(&path);
    for issue in validate_watch_config(&cfg) {
        eprintln!("[watch] Warning: {issue}");
    }
    println!(
        "Watching {} rule(s) from {} every {}s (Ctrl+C to stop)...",
        cfg.rules.len(),
        path.display(),
        interval_secs
    );

    let mut conn: Option<ControllerConnection> = ControllerConnection::auto_connect();
    let mut last_applied: Option<(usize, Option<LedTheme>, Option<String>)> = None;
    let mut alert_state = BatteryAlertState::default();
    let mut warned_readonly = false;

    loop {
        if let Some(res) = reload_watch_config_if_changed(&path, &mut last_mtime) {
            match res {
                Ok(new_cfg) => {
                    println!(
                        "[watch] Reloaded {} rule(s) from {}",
                        new_cfg.rules.len(),
                        path.display()
                    );
                    for issue in validate_watch_config(&new_cfg) {
                        eprintln!("[watch] Warning: {issue}");
                    }
                    cfg = new_cfg;
                    last_applied = None;
                }
                Err(e) => {
                    eprintln!("[watch] Keeping previous rules after reload error: {e}");
                }
            }
        }
        if let Some(ref mut c) = conn {
            if !c.check_device_present() {
                eprintln!("[watch] Controller disconnected; waiting for reconnect...");
                conn = None;
                last_applied = None;
                alert_state.reset();
                warned_readonly = false;
            }
        } else {
            conn = ControllerConnection::auto_connect();
            if let Some(ref c) = conn {
                warned_readonly = false;
                println!(
                    "[watch] Connected to {} ({})",
                    c.info.model_name,
                    c.info.transport.short_label()
                );
            }
        }

        if let Some(ref mut c) = conn {
            if !c.info.can_write_config {
                if !warned_readonly {
                    eprintln!(
                        "[watch] Connected controller '{}' is read-only; skipping profile writes until a writable interface is available.",
                        c.info.model_name
                    );
                    warned_readonly = true;
                }
                thread::sleep(Duration::from_secs(interval_secs));
                continue;
            }

            let procs = read_running_process_strings();
            let (target_slot, target_rgb, target_lib, reason) = match match_watch_rule(&cfg, &procs)
            {
                Some(rule) => (
                    rule.slot.saturating_sub(1).min(2) as usize,
                    rule.rgb.as_deref().and_then(|r| parse_rgb_theme(r).ok()),
                    rule.library_profile.clone(),
                    format!("matched '{}'", rule.process),
                ),
                None => (
                    cfg.default_slot.saturating_sub(1).min(2) as usize,
                    cfg.default_rgb
                        .as_deref()
                        .and_then(|r| parse_rgb_theme(r).ok()),
                    None,
                    "default".to_string(),
                ),
            };

            let desired = (target_slot, target_rgb, target_lib.clone());
            if last_applied != Some(desired.clone()) {
                // If rule specifies a local library profile, flash it into target_slot first.
                if let Some(ref lib_name) = target_lib {
                    match resolve_library_profile_path(&library_dir(), lib_name)
                        .and_then(|lib_path| load_slot_from_library(&lib_path))
                    {
                        Ok(profile) => {
                            if let Some(raw) = c.read_config() {
                                if let Some(mut rec) = ConfigRecord::decode(&raw) {
                                    rec.slots[target_slot] = profile;
                                    rec.cur_slot = target_slot as u16;
                                    let encoded = rec.encode_with_size(Some(&raw), c.cfg_size);
                                    if let Err(e) = c.write_config(&encoded) {
                                        eprintln!(
                                            "[watch] Failed to flash library profile '{lib_name}': {e}"
                                        );
                                    } else if let Err(e) = c.save_slot_macros(&rec.slots[target_slot])
                                    {
                                        eprintln!(
                                            "[watch] Failed to flash macros for '{lib_name}': {e}"
                                        );
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            eprintln!(
                                "[watch] Failed to load library profile '{lib_name}': {e}"
                            );
                        }
                    }
                }
                if c.switch_profile(target_slot).is_ok() {
                    alert_state.record_rule_theme(target_rgb);
                    let applied_rgb = if alert_state.should_apply_rule_rgb() {
                        if let Some(theme) = target_rgb {
                            let _ = c.set_led_theme(theme);
                            Some(theme)
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    println!(
                        "[watch] Switched to S{}{}{} ({reason})",
                        target_slot + 1,
                        target_lib
                            .as_ref()
                            .map(|l| format!(" [lib:{l}]"))
                            .unwrap_or_default(),
                        applied_rgb
                            .map(|t| format!(" + RGB {}", t.label()))
                            .unwrap_or_default()
                    );
                    last_applied = Some(desired);
                }
            }

            // Optional battery-reactive RGB alert
            if cfg.battery_reactive_rgb {
                if let Some(bat) = c.refresh_battery() {
                    let thresh = cfg.low_battery_threshold.clamp(5, 50);
                    match alert_state.evaluate(bat, thresh, || {
                        target_rgb.or_else(|| c.get_led_theme())
                    }) {
                        BatteryAlertAction::ActivateRed => {
                            let _ = c.apply_led_config(
                                target_slot,
                                LedTheme::Dynamic,
                                0x00FF_2222,
                                0x0033_0000,
                                0x00FF_2222,
                                0x0033_0000,
                                8,
                                &[0x00FF_2222; 24],
                            );
                            println!(
                                "[watch] Battery low ({bat}% <= {thresh}%) — set RGB alert red"
                            );
                        }
                        BatteryAlertAction::Restore(theme) => {
                            let _ = c.set_led_theme(theme);
                            println!(
                                "[watch] Battery recovered ({bat}%) — restored RGB {}",
                                theme.label()
                            );
                        }
                        BatteryAlertAction::ClearNoRestore => {
                            println!("[watch] Battery recovered ({bat}%) — cleared RGB alert");
                        }
                        BatteryAlertAction::None => {}
                    }
                }
            } else {
                match alert_state.disable() {
                    BatteryAlertAction::Restore(theme) => {
                        let _ = c.set_led_theme(theme);
                        println!(
                            "[watch] Battery-reactive RGB disabled — restored RGB {}",
                            theme.label()
                        );
                    }
                    BatteryAlertAction::ClearNoRestore => {
                        println!("[watch] Battery-reactive RGB disabled — cleared RGB alert");
                    }
                    BatteryAlertAction::ActivateRed | BatteryAlertAction::None => {}
                }
            }
        }

        thread::sleep(Duration::from_secs(interval_secs));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|v| (*v).to_string()).collect()
    }

    #[test]
    fn parse_empty_launches_gui() {
        assert_eq!(parse_args(&[]).unwrap(), None);
    }

    #[test]
    fn parse_status_and_battery_json() {
        assert_eq!(
            parse_args(&s(&["--status", "--json"])).unwrap(),
            Some(CliCommand::Status { json: true })
        );
        assert_eq!(
            parse_args(&s(&["--battery", "--json"])).unwrap(),
            Some(CliCommand::Battery { json: true })
        );
        assert_eq!(
            parse_args(&s(&["--list-devices"])).unwrap(),
            Some(CliCommand::ListDevices { json: false })
        );
        assert_eq!(
            parse_args(&s(&["--list-devices", "--json"])).unwrap(),
            Some(CliCommand::ListDevices { json: true })
        );
        assert!(parse_args(&s(&["--list-devices", "--bogus"])).is_err());
    }

    #[test]
    fn format_discovered_devices_renders_text_and_json() {
        use crate::device::Transport;
        assert_eq!(
            format_discovered_devices(&[], false),
            "No 8BitDo controllers discovered."
        );
        assert_eq!(format_discovered_devices(&[], true), "[]");

        let sample = vec![
            DiscoveredDevice {
                hidraw_path: PathBuf::from("/dev/hidraw3"),
                js_path: Some(PathBuf::from("/dev/input/js0")),
                event_path: Some(PathBuf::from("/dev/input/event12")),
                vid: 0x2dc8,
                pid: 0x310b,
                bus: 0x0003,
                transport: Transport::Usb,
                has_config_channel: true,
                permission_denied: false,
                name: "8BitDo Ultimate 2 (USB XInput)".to_string(),
            },
            DiscoveredDevice {
                hidraw_path: PathBuf::from("/dev/hidraw4"),
                js_path: None,
                event_path: None,
                vid: 0x2dc8,
                pid: 0x6012,
                bus: 0x0005,
                transport: Transport::Bluetooth,
                has_config_channel: false,
                permission_denied: true,
                name: "8BitDo Ultimate 2 (Bluetooth)".to_string(),
            },
        ];

        let text = format_discovered_devices(&sample, false);
        assert!(text.contains("/dev/hidraw3"));
        assert!(text.contains("[read/write]"));
        assert!(text.contains("2dc8:6012"));
        assert!(text.contains("[PERM DENIED]"));

        let json_out = format_discovered_devices(&sample, true);
        let parsed: serde_json::Value = serde_json::from_str(&json_out).unwrap();
        let arr = parsed.as_array().unwrap();
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[0]["pid"], "0x310b");
        assert_eq!(arr[0]["has_config_channel"], true);
        assert_eq!(arr[1]["permission_denied"], true);
        assert_eq!(arr[1]["transport"], "BT");
    }

    #[test]
    fn parse_slot_and_rgb() {
        assert_eq!(
            parse_args(&s(&["--slot", "2"])).unwrap(),
            Some(CliCommand::SetSlot(1))
        );
        assert_eq!(
            parse_args(&s(&["--rgb", "tracing"])).unwrap(),
            Some(CliCommand::SetRgb(LedTheme::Hotwheel))
        );
        assert!(parse_args(&s(&["--slot", "9"])).is_err());
        assert!(parse_args(&s(&["--rgb", "invalid"])).is_err());
    }

    #[test]
    fn parse_watch_with_interval() {
        assert_eq!(
            parse_args(&s(&["--watch", "/tmp/r.json", "--interval", "5"])).unwrap(),
            Some(CliCommand::Watch {
                rules_path: Some(PathBuf::from("/tmp/r.json")),
                interval_secs: 5,
            })
        );
    }

    #[test]
    fn watch_rule_matching_case_insensitive() {
        let cfg = WatchConfig::default();
        let procs = vec!["Steam".to_string(), "/Games/EldenRing.EXE".to_string()];
        let m = match_watch_rule(&cfg, &procs).expect("should match eldenring case-insensitively");
        assert_eq!(m.slot, 1);
        assert_eq!(m.rgb.as_deref(), Some("fire"));

        let none = match_watch_rule(&cfg, &["bash".to_string(), "firefox".to_string()]);
        assert!(none.is_none());
    }

    #[test]
    fn systemd_exec_start_quotes_paths_with_spaces() {
        let p = PathBuf::from("/home/user/My Apps/ultimate2-gpui");
        assert_eq!(
            format_systemd_exec_start(&p),
            "\"/home/user/My Apps/ultimate2-gpui\" --watch"
        );
    }

    #[test]
    fn watch_config_hot_reloads_when_mtime_changes() {
        let tmp = std::env::temp_dir().join(format!(
            "ultimate2-watch-reload-{}.json",
            std::process::id()
        ));
        let initial = WatchConfig::default();
        fs::write(&tmp, serde_json::to_string(&initial).unwrap()).unwrap();

        let mut last_mtime = file_mtime(&tmp);
        assert!(reload_watch_config_if_changed(&tmp, &mut last_mtime).is_none());

        // Simulate an older recorded mtime so reload triggers without sleeping.
        last_mtime = Some(SystemTime::UNIX_EPOCH);
        let updated = WatchConfig {
            default_slot: 3,
            ..Default::default()
        };
        fs::write(&tmp, serde_json::to_string(&updated).unwrap()).unwrap();

        let reloaded = reload_watch_config_if_changed(&tmp, &mut last_mtime)
            .expect("should reload on mtime change")
            .expect("valid JSON should parse");
        assert_eq!(reloaded.default_slot, 3);

        // Invalid JSON returns Err while updating mtime so we don't spam on every tick.
        last_mtime = Some(SystemTime::UNIX_EPOCH);
        fs::write(&tmp, "{ invalid json").unwrap();
        assert!(reload_watch_config_if_changed(&tmp, &mut last_mtime)
            .expect("should attempt reload")
            .is_err());

        let _ = fs::remove_file(&tmp);
    }

    #[test]
    fn init_rules_protects_existing_file_without_force() {
        assert_eq!(
            parse_args(&s(&["--init-rules"])).unwrap(),
            Some(CliCommand::InitRules { force: false })
        );
        assert_eq!(
            parse_args(&s(&["--init-rules", "--force"])).unwrap(),
            Some(CliCommand::InitRules { force: true })
        );
        assert!(parse_args(&s(&["--init-rules", "--bogus"])).is_err());

        let tmp = std::env::temp_dir().join(format!(
            "ultimate2-init-rules-{}.json",
            std::process::id()
        ));
        let _ = fs::remove_file(&tmp);

        init_rules_at(&tmp, false).expect("first init should succeed");
        fs::write(&tmp, "{\"custom\":true}").unwrap();

        let err = init_rules_at(&tmp, false).expect_err("should refuse overwrite without --force");
        assert!(err.contains("--force"));
        assert_eq!(fs::read_to_string(&tmp).unwrap(), "{\"custom\":true}");

        init_rules_at(&tmp, true).expect("--force should overwrite existing file");
        let parsed: WatchConfig =
            serde_json::from_str(&fs::read_to_string(&tmp).unwrap()).unwrap();
        assert_eq!(parsed.default_slot, 1);

        let _ = fs::remove_file(&tmp);
    }

    #[test]
    fn parse_presets_cli_args() {
        assert_eq!(
            parse_args(&s(&["--list-presets"])).unwrap(),
            Some(CliCommand::ListPresets { json: false })
        );
        assert_eq!(
            parse_args(&s(&["--list-presets", "--json"])).unwrap(),
            Some(CliCommand::ListPresets { json: true })
        );
        assert!(parse_args(&s(&["--list-presets", "--bad"])).is_err());
        assert_eq!(
            parse_args(&s(&["--preset", "2", "FPS"])).unwrap(),
            Some(CliCommand::ApplyPreset {
                slot: 1,
                preset_id: "fps".to_string(),
            })
        );
        assert!(parse_args(&s(&["--preset", "1", "nonexistent"])).is_err());
        assert!(parse_args(&s(&["--preset", "4", "fps"])).is_err());
    }

    #[test]
    fn parse_check_rules_args() {
        assert_eq!(
            parse_args(&s(&["--check-rules"])).unwrap(),
            Some(CliCommand::CheckRules {
                rules_path: None,
                json: false,
            })
        );
        assert_eq!(
            parse_args(&s(&["--check-rules", "--json"])).unwrap(),
            Some(CliCommand::CheckRules {
                rules_path: None,
                json: true,
            })
        );
        assert_eq!(
            parse_args(&s(&["--check-rules", "/tmp/custom.json"])).unwrap(),
            Some(CliCommand::CheckRules {
                rules_path: Some(PathBuf::from("/tmp/custom.json")),
                json: false,
            })
        );
        assert_eq!(
            parse_args(&s(&["--check-rules", "/tmp/custom.json", "--json"])).unwrap(),
            Some(CliCommand::CheckRules {
                rules_path: Some(PathBuf::from("/tmp/custom.json")),
                json: true,
            })
        );
        assert_eq!(
            parse_args(&s(&["--check-rules", "--json", "/tmp/custom.json"])).unwrap(),
            Some(CliCommand::CheckRules {
                rules_path: Some(PathBuf::from("/tmp/custom.json")),
                json: true,
            })
        );
        assert!(parse_args(&s(&["--check-rules", "--bad"])).is_err());
        assert!(parse_args(&s(&["--check-rules", "a.json", "b.json"])).is_err());
    }

    #[test]
    fn validate_watch_config_reports_invalid_fields_and_missing_library() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "ultimate2-lib-validate-{}",
            std::process::id()
        ));
        let _ = fs::create_dir_all(&tmp_dir);
        let valid_slot_json = ProfileSlot::default().to_json_pretty().unwrap();
        fs::write(tmp_dir.join("fighting.json"), valid_slot_json).unwrap();
        let named_slot = ProfileSlot {
            name: "My Souls Build".to_string(),
            ..Default::default()
        };
        fs::write(
            tmp_dir.join("souls-custom.json"),
            named_slot.to_json_pretty().unwrap(),
        )
        .unwrap();
        fs::write(tmp_dir.join("corrupt.json"), "{ not valid json").unwrap();

        let valid = WatchConfig {
            rules: vec![WatchRule {
                process: "eldenring".to_string(),
                slot: 1,
                rgb: Some("fire".to_string()),
                library_profile: Some("My Souls Build".to_string()),
            }],
            ..WatchConfig::default()
        };
        assert!(validate_watch_config_in_dir(&valid, &tmp_dir).is_empty());

        let invalid = WatchConfig {
            default_slot: 0,
            default_rgb: Some("neon".to_string()),
            battery_reactive_rgb: true,
            low_battery_threshold: 80,
            rules: vec![
                WatchRule {
                    process: "   ".to_string(),
                    slot: 4,
                    rgb: Some("rainbow".to_string()),
                    library_profile: Some("Missing Profile".to_string()),
                },
                WatchRule {
                    process: "sf6".to_string(),
                    slot: 2,
                    rgb: Some("fire".to_string()),
                    library_profile: Some("Fighting".to_string()),
                },
                WatchRule {
                    process: "SF6".to_string(),
                    slot: 3,
                    rgb: None,
                    library_profile: Some("Corrupt".to_string()),
                },
            ],
        };
        let issues = validate_watch_config_in_dir(&invalid, &tmp_dir);
        assert_eq!(issues.len(), 9);
        assert!(issues.iter().any(|i| i.contains("default_slot")));
        assert!(issues.iter().any(|i| i.contains("default_rgb")));
        assert!(issues.iter().any(|i| i.contains("low_battery_threshold")));
        assert!(issues.iter().any(|i| i.contains("empty process matcher")));
        assert!(issues.iter().any(|i| i.contains("invalid slot 4")));
        assert!(issues.iter().any(|i| i.contains("Unknown RGB theme 'rainbow'")));
        assert!(issues.iter().any(|i| i.contains("Missing Profile")));
        assert!(issues.iter().any(|i| i.contains("duplicate process matcher")));
        assert!(issues.iter().any(|i| i.contains("library profile 'Corrupt' is invalid")));

        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn parse_library_cli_args() {
        assert_eq!(
            parse_args(&s(&["--list-library"])).unwrap(),
            Some(CliCommand::ListLibrary { json: false })
        );
        assert_eq!(
            parse_args(&s(&["--list-library", "--json"])).unwrap(),
            Some(CliCommand::ListLibrary { json: true })
        );
        assert!(parse_args(&s(&["--list-library", "--bad"])).is_err());

        assert_eq!(
            parse_args(&s(&["--library", "3", "Elden Ring"])).unwrap(),
            Some(CliCommand::ApplyLibrary {
                slot: 2,
                name: "Elden Ring".to_string(),
            })
        );
        assert!(parse_args(&s(&["--library", "1", "   "])).is_err());
        assert!(parse_args(&s(&["--library", "4", "Elden Ring"])).is_err());
        assert!(parse_args(&s(&["--library", "1"])).is_err());

        assert_eq!(
            parse_args(&s(&["--save-library", "2"])).unwrap(),
            Some(CliCommand::SaveLibrary {
                slot: 1,
                name: None,
            })
        );
        assert_eq!(
            parse_args(&s(&["--save-library", "2", "Boss Fight"])).unwrap(),
            Some(CliCommand::SaveLibrary {
                slot: 1,
                name: Some("Boss Fight".to_string()),
            })
        );
        assert!(parse_args(&s(&["--save-library", "2", "   "])).is_err());
        assert!(parse_args(&s(&["--save-library", "2", "Boss", "extra"])).is_err());
        assert!(parse_args(&s(&["--save-library", "4"])).is_err());

        assert_eq!(
            parse_args(&s(&["--delete-library", "Boss Fight"])).unwrap(),
            Some(CliCommand::DeleteLibrary {
                name: "Boss Fight".to_string(),
            })
        );
        assert!(parse_args(&s(&["--delete-library"])).is_err());
        assert!(parse_args(&s(&["--delete-library", "   "])).is_err());
        assert!(parse_args(&s(&["--delete-library", "Boss", "extra"])).is_err());
    }

    #[test]
    fn delete_library_profile_removes_matching_entry() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "ultimate2-lib-delete-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir).unwrap();
        let slot = ProfileSlot {
            name: "Arena Custom".to_string(),
            ..Default::default()
        };
        let file_path = tmp_dir.join("arena-custom.json");
        fs::write(&file_path, slot.to_json_pretty().unwrap()).unwrap();

        let deleted = delete_library_profile_in_dir(&tmp_dir, "arena custom")
            .expect("should delete by display name");
        assert_eq!(deleted, file_path);
        assert!(!file_path.exists());
        assert!(delete_library_profile_in_dir(&tmp_dir, "arena custom").is_err());

        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn resolve_library_profile_matches_stem_and_display_name() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "ultimate2-lib-resolve-{}",
            std::process::id()
        ));
        let _ = fs::create_dir_all(&tmp_dir);
        let slot = ProfileSlot {
            name: "My Souls Build".to_string(),
            ..Default::default()
        };
        let file_path = tmp_dir.join("souls-custom.json");
        fs::write(&file_path, slot.to_json_pretty().unwrap()).unwrap();

        assert_eq!(
            resolve_library_profile_path(&tmp_dir, "souls-custom").unwrap(),
            file_path
        );
        assert_eq!(
            resolve_library_profile_path(&tmp_dir, "my souls build").unwrap(),
            file_path
        );
        assert!(resolve_library_profile_path(&tmp_dir, "nonexistent").is_err());

        // Symbol-only queries must never collide with an existing `profile.json` fallback file.
        let fallback_file = tmp_dir.join("profile.json");
        fs::write(&fallback_file, ProfileSlot::default().to_json_pretty().unwrap()).unwrap();
        assert!(resolve_library_profile_path(&tmp_dir, "!!!").is_err());
        assert!(resolve_library_profile_path(&tmp_dir, "---").is_err());
        assert_eq!(
            resolve_library_profile_path(&tmp_dir, "profile").unwrap(),
            fallback_file
        );

        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn parse_rejects_unexpected_extra_arguments() {
        assert!(parse_args(&s(&["--status", "--bogus"])).is_err());
        assert!(parse_args(&s(&["--battery", "extra"])).is_err());
        assert!(parse_args(&s(&["--slot", "1", "extra"])).is_err());
        assert!(parse_args(&s(&["--rgb", "fire", "extra"])).is_err());
        assert!(parse_args(&s(&["--preset", "1", "fps", "extra"])).is_err());
        assert!(parse_args(&s(&["--library", "1", "Elden", "extra"])).is_err());
        assert!(parse_args(&s(&["--export", "1", "a.json", "extra"])).is_err());
        assert!(parse_args(&s(&["--import", "1", "a.json", "extra"])).is_err());
        assert!(parse_args(&s(&["--backup", "a.json", "extra"])).is_err());
        assert!(parse_args(&s(&["--restore", "a.json", "extra"])).is_err());
        assert!(parse_args(&s(&["--watch", "a.json", "b.json"])).is_err());
    }

    #[test]
    fn watch_config_roundtrip_with_library_and_battery_rgb() {
        let cfg = WatchConfig {
            default_slot: 2,
            default_rgb: Some("fire".to_string()),
            battery_reactive_rgb: true,
            low_battery_threshold: 18,
            rules: vec![WatchRule {
                process: "hollowknight".to_string(),
                slot: 3,
                rgb: Some("custom".to_string()),
                library_profile: Some("Fighting".to_string()),
            }],
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: WatchConfig = serde_json::from_str(&json).unwrap();
        assert!(decoded.battery_reactive_rgb);
        assert_eq!(decoded.low_battery_threshold, 18);
        assert_eq!(decoded.rules[0].library_profile.as_deref(), Some("Fighting"));
    }

    #[test]
    fn battery_alert_state_preserves_alert_and_restores_theme() {
        let mut st = BatteryAlertState::default();
        assert!(st.should_apply_rule_rgb());

        // Above threshold: no action.
        assert_eq!(
            st.evaluate(50, 20, || Some(LedTheme::Custom)),
            BatteryAlertAction::None
        );

        // Drops to threshold: activates red and remembers hardware theme.
        assert_eq!(
            st.evaluate(20, 20, || Some(LedTheme::Custom)),
            BatteryAlertAction::ActivateRed
        );
        assert!(!st.should_apply_rule_rgb());

        // Rule switch while alert is active records new theme without cancelling red alert.
        st.record_rule_theme(Some(LedTheme::Hotwheel));
        assert!(!st.should_apply_rule_rgb());

        // Hysteresis band (21..=25) keeps alert active.
        assert_eq!(
            st.evaluate(25, 20, || Some(LedTheme::Dynamic)),
            BatteryAlertAction::None
        );
        assert!(!st.should_apply_rule_rgb());

        // Battery recovers above threshold + 5: restores the latest rule theme.
        assert_eq!(
            st.evaluate(26, 20, || Some(LedTheme::Dynamic)),
            BatteryAlertAction::Restore(LedTheme::Hotwheel)
        );
        assert!(st.should_apply_rule_rgb());

        // Disabling battery_reactive_rgb while an alert is active clears and restores theme.
        assert_eq!(
            st.evaluate(15, 20, || Some(LedTheme::Custom)),
            BatteryAlertAction::ActivateRed
        );
        assert!(!st.should_apply_rule_rgb());
        assert_eq!(st.disable(), BatteryAlertAction::Restore(LedTheme::Custom));
        assert!(st.should_apply_rule_rgb());
        assert_eq!(st.disable(), BatteryAlertAction::None);
    }

    #[test]
    fn parse_rejects_empty_file_paths_and_write_creates_parents() {
        assert!(parse_args(&s(&["--export", "1", "   "])).is_err());
        assert!(parse_args(&s(&["--import", "1", ""])).is_err());
        assert!(parse_args(&s(&["--backup", " "])).is_err());
        assert!(parse_args(&s(&["--restore", ""])).is_err());
        assert!(parse_args(&s(&["--check-rules", "   "])).is_err());
        assert!(parse_args(&s(&["--watch", ""])).is_err());

        let base = std::env::temp_dir().join(format!(
            "ultimate2-nested-export-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        let nested = base.join("sub").join("slot1.json");
        write_json_file(&nested, "{\"ok\":true}").expect("should create nested dirs and write");
        assert_eq!(fs::read_to_string(&nested).unwrap(), "{\"ok\":true}");

        // Atomic overwrite replaces contents and leaves no stray temporary files behind.
        write_json_file(&nested, "{\"ok\":2}").expect("atomic overwrite should succeed");
        assert_eq!(fs::read_to_string(&nested).unwrap(), "{\"ok\":2}");
        let entries: Vec<_> = fs::read_dir(nested.parent().unwrap())
            .unwrap()
            .flatten()
            .collect();
        assert_eq!(entries.len(), 1);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn apply_slot_to_raw_config_preserves_sibling_slots_and_rejects_missing_read() {
        use crate::protocol::CFG_SIZE;

        let preset = build_preset("fps");
        assert!(apply_slot_to_raw_config(None, 0, preset.clone(), CFG_SIZE).is_err());
        assert!(apply_slot_to_raw_config(Some(&[0u8; 16]), 0, preset.clone(), CFG_SIZE).is_err());

        let mut existing = ConfigRecord::default();
        existing.slots[0].name = "Keep Slot 1".to_string();
        existing.slots[2].name = "Keep Slot 3".to_string();
        existing.slots[2].ls_start = 17;
        let raw = existing.encode(None);

        let (updated, encoded) = apply_slot_to_raw_config(Some(&raw), 1, preset, CFG_SIZE)
            .expect("valid raw config should update target slot");
        assert_eq!(updated.slots[0].name, "Keep Slot 1");
        assert_eq!(updated.slots[1].name, "FPS Pro");
        assert_eq!(updated.slots[2].name, "Keep Slot 3");

        let decoded = ConfigRecord::decode(&encoded).expect("encoded config should decode");
        assert_eq!(decoded.slots[2].ls_start, 17);
        assert_eq!(decoded.slots[1].mappings[18], 0x0000_2000);
    }

    #[test]
    fn parse_and_format_match_rule() {
        assert_eq!(
            parse_args(&s(&["--match-rule", "eldenring.exe"])).unwrap(),
            Some(CliCommand::MatchRule {
                process: "eldenring.exe".to_string(),
                rules_path: None,
                json: false,
            })
        );
        assert_eq!(
            parse_args(&s(&["--match-rule", "forza", "/tmp/r.json", "--json"])).unwrap(),
            Some(CliCommand::MatchRule {
                process: "forza".to_string(),
                rules_path: Some(PathBuf::from("/tmp/r.json")),
                json: true,
            })
        );
        assert_eq!(
            parse_args(&s(&["match-rule", "forza", "--json", "/tmp/r.json"])).unwrap(),
            Some(CliCommand::MatchRule {
                process: "forza".to_string(),
                rules_path: Some(PathBuf::from("/tmp/r.json")),
                json: true,
            })
        );
        assert!(parse_args(&s(&["--match-rule"])).is_err());
        assert!(parse_args(&s(&["--match-rule", "   "])).is_err());
        assert!(parse_args(&s(&["--match-rule", "--json"])).is_err());
        assert!(parse_args(&s(&["--match-rule", "forza", "--bad"])).is_err());
        assert!(parse_args(&s(&["--match-rule", "forza", "a.json", "b.json"])).is_err());

        let cfg = WatchConfig {
            default_slot: 2,
            default_rgb: Some("off".to_string()),
            rules: vec![WatchRule {
                process: "cyberpunk".to_string(),
                slot: 3,
                rgb: Some("tracing".to_string()),
                library_profile: Some("FPS Pro".to_string()),
            }],
            ..Default::default()
        };
        let path = Path::new("/tmp/rules.json");

        let hit_text = format_rule_match(&cfg, "/Games/Cyberpunk2077.exe", path, false);
        assert!(hit_text.contains("Matched rule #1 ('cyberpunk')"));
        assert!(hit_text.contains("Slot:    S3"));
        assert!(hit_text.contains("RGB:     tracing"));
        assert!(hit_text.contains("Library: FPS Pro"));

        let hit_json: serde_json::Value =
            serde_json::from_str(&format_rule_match(&cfg, "Cyberpunk2077", path, true)).unwrap();
        assert_eq!(hit_json["matched"], true);
        assert_eq!(hit_json["rule_index"], 1);
        assert_eq!(hit_json["slot"], 3);
        assert_eq!(hit_json["library_profile"], "FPS Pro");

        let miss_text = format_rule_match(&cfg, "firefox", path, false);
        assert!(miss_text.contains("No rule matched 'firefox'"));
        assert!(miss_text.contains("Slot:    S2"));

        let miss_json: serde_json::Value =
            serde_json::from_str(&format_rule_match(&cfg, "firefox", path, true)).unwrap();
        assert_eq!(miss_json["matched"], false);
        assert!(miss_json["rule_index"].is_null());
        assert_eq!(miss_json["slot"], 2);
        assert_eq!(miss_json["rgb"], "off");
    }
}
