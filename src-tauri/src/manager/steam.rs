//! Auto-detect Deadlock Steam installation across all local drives and Steam libraries.

use std::fs;
use std::path::{Path, PathBuf};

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

/// Discover the user's Deadlock folder automatically via Windows Registry + `libraryfolders.vdf`.
pub fn detect_deadlock_dir() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    #[cfg(windows)]
    {
        if let Some(steam_root) = read_steam_registry_path() {
            candidates.push(steam_root.join("steamapps").join("common").join("Deadlock"));
            let vdf = steam_root.join("steamapps").join("libraryfolders.vdf");
            if let Ok(content) = fs::read_to_string(&vdf) {
                for lib in parse_library_paths(&content) {
                    candidates.push(lib.join("steamapps").join("common").join("Deadlock"));
                }
            }
        }
    }

    for drive in ['C', 'D', 'E', 'F', 'B', 'G', 'H'] {
        candidates.push(PathBuf::from(format!("{drive}:\\SteamLibrary\\steamapps\\common\\Deadlock")));
        candidates.push(PathBuf::from(format!("{drive}:\\Steam\\steamapps\\common\\Deadlock")));
        candidates.push(PathBuf::from(format!(
            "{drive}:\\Program Files (x86)\\Steam\\steamapps\\common\\Deadlock"
        )));
    }

    candidates.into_iter().find(|p| is_valid_deadlock_dir(p))
}

#[cfg(windows)]
fn read_steam_registry_path() -> Option<PathBuf> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let steam = hkcu.open_subkey("Software\\Valve\\Steam").ok()?;
    let val: String = steam.get_value("SteamPath").ok()?;
    Some(PathBuf::from(val.replace('/', "\\")))
}

fn parse_library_paths(vdf: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for line in vdf.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("\"path\"") {
            let parts: Vec<&str> = trimmed.split('"').collect();
            if parts.len() >= 4 {
                let raw = parts[3].replace("\\\\", "\\");
                out.push(PathBuf::from(raw));
            }
        }
    }
    out
}
