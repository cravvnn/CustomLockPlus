//! Auto-detect Deadlock Steam installation across all local drives and Steam libraries,
//! plus lightweight persistence for manually selected install folders.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AppSettings {
    deadlock_dir: Option<String>,
    #[serde(default = "default_true")]
    auto_check_updates: bool,
}

fn default_true() -> bool {
    true
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            deadlock_dir: None,
            auto_check_updates: true,
        }
    }
}

fn settings_file_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("CustomLockPlus").join("settings.json")
}

fn read_app_settings() -> AppSettings {
    fs::read_to_string(settings_file_path())
        .ok()
        .and_then(|raw| serde_json::from_str::<AppSettings>(&raw).ok())
        .unwrap_or_default()
}

fn write_app_settings(settings: &AppSettings) {
    let path = settings_file_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        let _ = fs::write(path, json);
    }
}

/// Load whether background update metadata checks are enabled (defaults to true).
pub fn load_auto_check_updates() -> bool {
    read_app_settings().auto_check_updates
}

/// Persist the background update check preference without disturbing saved install path.
pub fn save_auto_check_updates(enabled: bool) {
    let mut settings = read_app_settings();
    settings.auto_check_updates = enabled;
    write_app_settings(&settings);
}

/// Load a previously saved custom Deadlock install path if it still exists and is valid.
pub fn load_saved_deadlock_dir() -> Option<PathBuf> {
    let parsed = read_app_settings();
    let path = PathBuf::from(parsed.deadlock_dir?.trim());
    if is_valid_deadlock_dir(&path) {
        Some(path)
    } else {
        None
    }
}

/// Persist a valid Deadlock install path so custom folders survive app restarts.
pub fn save_deadlock_dir(dir: &Path) {
    if !is_valid_deadlock_dir(dir) {
        return;
    }
    let mut settings = read_app_settings();
    settings.deadlock_dir = Some(dir.to_string_lossy().into_owned());
    write_app_settings(&settings);
}

/// Verify whether a directory is a valid Deadlock root (`<root>/game/citadel/pak01_dir.vpk`).
pub fn is_valid_deadlock_dir<P: AsRef<Path>>(dir: P) -> bool {
    let p = dir.as_ref();
    p.join("game")
        .join("citadel")
        .join("pak01_dir.vpk")
        .is_file()
}

pub fn citadel_dir(deadlock_root: &Path) -> PathBuf {
    deadlock_root.join("game").join("citadel")
}

pub fn game_vpk_path(deadlock_root: &Path) -> PathBuf {
    citadel_dir(deadlock_root).join("pak01_dir.vpk")
}

pub fn addons_dir(deadlock_root: &Path) -> PathBuf {
    citadel_dir(deadlock_root).join("addons")
}

pub fn addons_disabled_dir(deadlock_root: &Path) -> PathBuf {
    citadel_dir(deadlock_root).join("addons_disabled")
}

/// Discover the user's Deadlock folder automatically via saved path, Windows Registry,
/// `libraryfolders.vdf`, and mounted local drives.
pub fn detect_deadlock_dir() -> Option<PathBuf> {
    if let Some(saved) = load_saved_deadlock_dir() {
        return Some(saved);
    }

    let mut candidates: Vec<PathBuf> = Vec::new();

    #[cfg(windows)]
    {
        for steam_root in read_steam_registry_paths() {
            candidates.push(steam_root.join("steamapps").join("common").join("Deadlock"));
            let vdf = steam_root.join("steamapps").join("libraryfolders.vdf");
            if let Ok(content) = fs::read_to_string(&vdf) {
                for lib in parse_library_paths(&content) {
                    candidates.push(lib.join("steamapps").join("common").join("Deadlock"));
                }
            }
        }
    }

    for drive in 'A'..='Z' {
        let root = format!("{drive}:\\");
        if !Path::new(&root).exists() {
            continue;
        }
        candidates.push(PathBuf::from(format!(
            "{drive}:\\SteamLibrary\\steamapps\\common\\Deadlock"
        )));
        candidates.push(PathBuf::from(format!(
            "{drive}:\\Steam\\steamapps\\common\\Deadlock"
        )));
        candidates.push(PathBuf::from(format!(
            "{drive}:\\Program Files (x86)\\Steam\\steamapps\\common\\Deadlock"
        )));
        candidates.push(PathBuf::from(format!(
            "{drive}:\\Program Files\\Steam\\steamapps\\common\\Deadlock"
        )));
    }

    candidates.into_iter().find(|p| is_valid_deadlock_dir(p))
}

#[cfg(windows)]
fn read_steam_registry_paths() -> Vec<PathBuf> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;

    let mut roots = Vec::new();
    let queries = [
        (HKEY_CURRENT_USER, "Software\\Valve\\Steam", "SteamPath"),
        (
            HKEY_LOCAL_MACHINE,
            "SOFTWARE\\WOW6432Node\\Valve\\Steam",
            "InstallPath",
        ),
        (HKEY_LOCAL_MACHINE, "SOFTWARE\\Valve\\Steam", "InstallPath"),
    ];
    for (hive, subkey, value_name) in queries {
        let root = RegKey::predef(hive);
        if let Ok(key) = root.open_subkey(subkey) {
            if let Ok(val) = key.get_value::<String, _>(value_name) {
                let p = PathBuf::from(val.replace('/', "\\"));
                if !roots.contains(&p) {
                    roots.push(p);
                }
            }
        }
    }
    roots
}

fn parse_library_paths(vdf: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for line in vdf.lines() {
        let trimmed = line.trim();
        let parts: Vec<&str> = trimmed.split('"').collect();
        if parts.len() >= 4 && parts[1].eq_ignore_ascii_case("path") {
            let raw = parts[3].replace("\\\\", "\\");
            if !raw.is_empty() {
                out.push(PathBuf::from(raw));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_library_paths_case_insensitive() {
        let sample = r#"
"libraryfolders"
{
    "0"
    {
        "path"      "C:\\Program Files (x86)\\Steam"
    }
    "1"
    {
        "Path"      "D:\\Games\\SteamLibrary"
    }
}
"#;
        let paths = parse_library_paths(sample);
        assert_eq!(paths.len(), 2);
        assert_eq!(paths[0], PathBuf::from("C:\\Program Files (x86)\\Steam"));
        assert_eq!(paths[1], PathBuf::from("D:\\Games\\SteamLibrary"));
    }
}
