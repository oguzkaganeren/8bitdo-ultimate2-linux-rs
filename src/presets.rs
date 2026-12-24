//! Built-in genre presets and unlimited local profile library storage.

use crate::cli::config_root_dir;
use crate::protocol::{
    default_mappings, ConfigRecord, MacroRecord, ProfileSlot, FEAT_TRIGGER_RUMBLE,
};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct LibraryEntry {
    pub name: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone, Copy)]
pub struct BuiltInPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub summary: &'static str,
}

pub const BUILTIN_PRESETS: &[BuiltInPreset] = &[
    BuiltInPreset {
        id: "fps",
        label: "FPS Pro",
        summary: "Hair triggers (35%), paddles A/B/X/Y, low rumble",
    },
    BuiltInPreset {
        id: "racing",
        label: "Racing Sim",
        summary: "Full linear triggers, paddle shifters LB/RB, high rumble",
    },
    BuiltInPreset {
        id: "fighting",
        label: "Fighting",
        summary: "Fast triggers, combo paddles, zero rumble",
    },
    BuiltInPreset {
        id: "nintendo",
        label: "Nintendo A/B",
        summary: "Swaps A<->B and X<->Y for Switch muscle memory",
    },
];

pub fn find_builtin_preset(id: &str) -> Option<&'static BuiltInPreset> {
    let needle = id.trim();
    BUILTIN_PRESETS
        .iter()
        .find(|p| p.id.eq_ignore_ascii_case(needle))
}

pub fn build_preset(id: &str) -> ProfileSlot {
    let mut slot = ProfileSlot::default();
    let mut maps = default_mappings();

    match id {
        "fps" => {
            slot.name = "FPS Pro".to_string();
            slot.ls_start = 3;
            slot.ls_end = 128;
            slot.rs_start = 2;
            slot.rs_end = 128;
            slot.set_lt_pct(0, 35);
            slot.set_rt_pct(0, 35);
            slot.rumble_left = 0.25;
            slot.rumble_right = 0.25;
            slot.trigger_rumble_left = 20;
            slot.trigger_rumble_right = 20;
            // P1=A (jump), P2=B (crouch), P3=X (reload), P4=Y (weapon swap)
            maps[18] = 0x0000_2000;
            maps[19] = 0x0000_1000;
            maps[20] = 0x0000_0010;
            maps[21] = 0x0000_0020;
            slot.mappings = maps;
            slot.led_dynamic_color = 0x005A_C8FA;
            slot.led_dynamic_bg = 0x000E_2A47;
        }
        "racing" => {
            slot.name = "Racing Sim".to_string();
            slot.ls_start = 0;
            slot.ls_end = 128;
            slot.rs_start = 4;
            slot.rs_end = 128;
            slot.set_lt_pct(0, 100);
            slot.set_rt_pct(0, 100);
            slot.rumble_left = 0.85;
            slot.rumble_right = 0.85;
            slot.trigger_rumble_left = 80;
            slot.trigger_rumble_right = 80;
            slot.set_feature(FEAT_TRIGGER_RUMBLE, true);
            // P1=RB (upshift), P2=LB (downshift)
            maps[18] = 0x0000_0800;
            maps[19] = 0x0000_0400;
            slot.mappings = maps;
            slot.led_hotwheel_color = 0x00FF_5500;
            slot.led_hotwheel_bg = 0x0022_0800;
            slot.led_hotwheel_speed = 12;
        }
        "fighting" => {
            slot.name = "Fighting".to_string();
            slot.ls_start = 5;
            slot.ls_end = 128;
            slot.rs_start = 5;
            slot.rs_end = 128;
            slot.set_lt_pct(0, 25);
            slot.set_rt_pct(0, 25);
            slot.rumble_left = 0.0;
            slot.rumble_right = 0.0;
            slot.trigger_rumble_left = 0;
            slot.trigger_rumble_right = 0;
            // P1=LB+RB combo, P2=X+Y combo
            maps[18] = 0x0000_0400 | 0x0000_0800;
            maps[19] = 0x0000_0010 | 0x0000_0020;
            slot.mappings = maps;
            slot.led_custom = std::array::from_fn(|i| if i < 12 { 0x00EF_4444 } else { 0x00F2_D675 });
        }
        "nintendo" => {
            slot.name = "Nintendo A/B".to_string();
            // Swap A (0) <-> B (1) and X (2) <-> Y (3)
            maps[0] = 0x0000_1000; // physical A -> B
            maps[1] = 0x0000_2000; // physical B -> A
            maps[2] = 0x0000_0020; // physical X -> Y
            maps[3] = 0x0000_0010; // physical Y -> X
            slot.mappings = maps;
            slot.led_custom = std::array::from_fn(|i| if i < 12 { 0x0000_C3E3 } else { 0x00FF_4554 });
        }
        _ => {}
    }
    slot
}

pub fn library_dir() -> PathBuf {
    config_root_dir().join("library")
}

pub fn full_backup_path() -> PathBuf {
    config_root_dir().join("backup-all.json")
}

pub fn sanitize_filename(name: &str) -> String {
    let slug: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = slug.trim_matches('-');
    if trimmed.is_empty() {
        "profile".to_string()
    } else {
        trimmed.chars().take(40).collect()
    }
}

pub fn list_library_profiles() -> Vec<LibraryEntry> {
    let dir = library_dir();
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("profile")
            .to_string();
        let display_name = fs::read_to_string(&path)
            .ok()
            .and_then(|t| ProfileSlot::from_json(&t).ok())
            .map(|p| {
                let n = p.name.trim();
                if n.is_empty() {
                    stem.clone()
                } else {
                    n.to_string()
                }
            })
            .unwrap_or(stem);
        out.push(LibraryEntry {
            name: display_name,
            path,
        });
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

pub fn save_slot_to_library(slot: &ProfileSlot) -> Result<PathBuf, String> {
    let dir = library_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Create dir failed: {e}"))?;
    let fname = format!("{}.json", sanitize_filename(&slot.name));
    let path = dir.join(fname);
    let json = slot
        .to_json_pretty()
        .map_err(|e| format!("Serialize error: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("Write error: {e}"))?;
    Ok(path)
}

pub fn load_slot_from_library(path: &Path) -> Result<ProfileSlot, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("Read error: {e}"))?;
    ProfileSlot::from_json(&text).map_err(|e| format!("Invalid JSON: {e}"))
}

pub fn delete_library_profile(path: &Path) -> Result<(), String> {
    fs::remove_file(path).map_err(|e| format!("Delete error: {e}"))
}

pub fn save_full_backup(cfg: &ConfigRecord) -> Result<PathBuf, String> {
    let path = full_backup_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Create dir failed: {e}"))?;
    }
    let json = cfg
        .to_json_pretty()
        .map_err(|e| format!("Serialize error: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("Write error: {e}"))?;
    Ok(path)
}

pub fn load_full_backup() -> Result<ConfigRecord, String> {
    let path = full_backup_path();
    let text = fs::read_to_string(&path)
        .map_err(|_| format!("No backup found at {}", path.display()))?;
    ConfigRecord::from_json(&text).map_err(|e| format!("Invalid backup JSON: {e}"))
}

pub fn macros_dir() -> PathBuf {
    config_root_dir().join("macros")
}

pub fn save_macro_json(rec: &MacroRecord, fallback_idx: usize) -> Result<PathBuf, String> {
    let dir = macros_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Create dir failed: {e}"))?;
    let base = if rec.name.trim().is_empty() {
        format!("macro-{}", fallback_idx + 1)
    } else {
        sanitize_filename(&rec.name)
    };
    let path = dir.join(format!("{base}.json"));
    let json = serde_json::to_string_pretty(rec).map_err(|e| format!("Serialize error: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("Write error: {e}"))?;
    Ok(path)
}

pub fn load_macro_json(path: &Path) -> Result<MacroRecord, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("Read error: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("Invalid macro JSON: {e}"))
}

pub fn list_saved_macros() -> Vec<LibraryEntry> {
    let dir = macros_dir();
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("macro")
            .to_string();
        let display_name = fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str::<MacroRecord>(&t).ok())
            .map(|m| {
                let n = m.name.trim();
                if n.is_empty() { stem.clone() } else { n.to_string() }
            })
            .unwrap_or(stem);
        out.push(LibraryEntry {
            name: display_name,
            path,
        });
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

pub fn rgb_favorites_path() -> PathBuf {
    config_root_dir().join("rgb-favorites.json")
}

pub fn load_rgb_favorites() -> Vec<u32> {
    fs::read_to_string(rgb_favorites_path())
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<u32>>(&t).ok())
        .unwrap_or_default()
}

pub fn save_rgb_favorites(colors: &[u32]) -> Result<(), String> {
    let path = rgb_favorites_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Create dir failed: {e}"))?;
    }
    let json = serde_json::to_string_pretty(colors).map_err(|e| format!("Serialize error: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("Write error: {e}"))
}

/// Parse a `#RRGGBB` or `RRGGBB` hex color string into `0x00RRGGBB`.
pub fn parse_hex_color(input: &str) -> Option<u32> {
    let cleaned = input.trim().trim_start_matches('#');
    if cleaned.len() != 6 || !cleaned.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(cleaned, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_filename_handles_spaces_and_symbols() {
        assert_eq!(sanitize_filename("FPS Pro! 2026"), "fps-pro--2026");
        assert_eq!(sanitize_filename("   "), "profile");
        assert_eq!(sanitize_filename("Elden_Ring-1"), "elden_ring-1");
    }

    #[test]
    fn builtin_presets_apply_expected_mappings() {
        let fps = build_preset("fps");
        assert!((34..=36).contains(&fps.lt_end_pct()));
        assert_eq!(fps.mappings[18], 0x0000_2000); // P1 -> A

        let nin = build_preset("nintendo");
        assert_eq!(nin.mappings[0], 0x0000_1000); // A -> B
        assert_eq!(nin.mappings[1], 0x0000_2000); // B -> A
        assert_eq!(nin.mappings[2], 0x0000_0020); // X -> Y
        assert_eq!(nin.mappings[3], 0x0000_0010); // Y -> X

        let race = build_preset("racing");
        assert!(race.has_feature(FEAT_TRIGGER_RUMBLE));
        assert_eq!(race.mappings[18], 0x0000_0800); // P1 -> RB
    }

    #[test]
    fn find_builtin_preset_matches_case_insensitively() {
        assert_eq!(find_builtin_preset("fps").map(|p| p.id), Some("fps"));
        assert_eq!(find_builtin_preset("  RACING ").map(|p| p.id), Some("racing"));
        assert!(find_builtin_preset("unknown").is_none());
    }

    #[test]
    fn parse_hex_color_valid_and_invalid() {
        assert_eq!(parse_hex_color("#5AC8FA"), Some(0x005A_C8FA));
        assert_eq!(parse_hex_color("ff00aa"), Some(0x00FF_00AA));
        assert_eq!(parse_hex_color("  #000000 "), Some(0));
        assert_eq!(parse_hex_color("#FFF"), None);
        assert_eq!(parse_hex_color("ZZZZZZ"), None);
    }
}
