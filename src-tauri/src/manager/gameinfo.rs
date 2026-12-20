//! Safe, idempotent `gameinfo.gi` manager ensuring `Game citadel/addons` is mounted above
//! `Game citadel` (and other addon paths). Never injects `ConVars` into `gameinfo.gi`.

use std::fs;
use std::path::Path;

use crate::manager::steam::citadel_dir;

const OUTLINE_START_MARKER: &str = "// CustomLock+ outlines start";
const OUTLINE_END_MARKER: &str = "// CustomLock+ outlines end";

/// Check whether `game/citadel/gameinfo.gi` already mounts `citadel/addons`.
pub fn is_addons_mounted(deadlock_root: &Path) -> Result<bool, String> {
    let path = citadel_dir(deadlock_root).join("gameinfo.gi");
    let text =
        fs::read_to_string(&path).map_err(|e| format!("Failed to read gameinfo.gi: {e}"))?;
    Ok(has_addons_search_path(&text))
}

fn ensure_backup(gi_path: &Path) {
    let backup = gi_path.with_extension("gi.customlock_backup");
    if !backup.exists() {
        let _ = fs::copy(gi_path, &backup);
    }
}

/// Ensure `Game citadel/addons` is present at top priority inside `SearchPaths {`.
/// Preserves all existing lines and makes a one-time backup before modifying.
pub fn ensure_addons_mounted(deadlock_root: &Path) -> Result<bool, String> {
    let gi_path = citadel_dir(deadlock_root).join("gameinfo.gi");
    let text = fs::read_to_string(&gi_path)
        .map_err(|e| format!("Failed to read gameinfo.gi: {e}"))?;

    if has_addons_search_path(&text) {
        return Ok(false);
    }

    ensure_backup(&gi_path);

    let line_ending = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(|l| l.to_string()).collect();

    // Insert before the FIRST `Game citadel...` or `Mod citadel` inside SearchPaths so
    // CustomLock+ takes precedence over base citadel and lower-priority addon folders.
    let mut insert_idx = None;
    let mut in_search_paths = false;
    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed == "SearchPaths" {
            in_search_paths = true;
            continue;
        }
        if in_search_paths {
            if trimmed == "}" {
                break;
            }
            if trimmed.starts_with("//") {
                continue;
            }
            let tokens: Vec<&str> = trimmed.split_whitespace().collect();
            if tokens.len() >= 2
                && (tokens[0] == "Game" || tokens[0] == "Mod")
                && (tokens[1] == "citadel" || tokens[1].starts_with("citadel/"))
            {
                insert_idx = Some(i);
                break;
            }
        }
    }

    let idx = insert_idx.ok_or_else(|| {
        "Could not locate SearchPaths -> Game citadel inside gameinfo.gi".to_string()
    })?;
    lines.insert(idx, "\t\t\tGame\t\t\t\tcitadel/addons".to_string());

    let mut updated = lines.join(line_ending);
    if text.ends_with('\n') {
        updated.push_str(line_ending);
    }

    fs::write(&gi_path, updated).map_err(|e| format!("Failed to write gameinfo.gi: {e}"))?;
    Ok(true)
}

/// Strip any legacy CustomLock+ outline ConVars block that an older build may have written to
/// `gameinfo.gi`. CustomLock+ never writes `ConVars` into `gameinfo.gi` so live matchmaking stays safe.
pub fn strip_legacy_outline_convars(deadlock_root: &Path) -> Result<bool, String> {
    let gi_path = citadel_dir(deadlock_root).join("gameinfo.gi");
    if !gi_path.exists() {
        return Ok(false);
    }
    let text = fs::read_to_string(&gi_path)
        .map_err(|e| format!("Failed to read gameinfo.gi: {e}"))?;
    if !text.contains(OUTLINE_START_MARKER) {
        return Ok(false);
    }
    let line_ending = if text.contains("\r\n") { "\r\n" } else { "\n" };

    let mut lines: Vec<String> = Vec::new();
    let mut skipping = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed == OUTLINE_START_MARKER {
            skipping = true;
            continue;
        }
        if skipping {
            if trimmed == OUTLINE_END_MARKER {
                skipping = false;
            }
            continue;
        }
        lines.push(line.to_string());
    }

    let mut updated = lines.join(line_ending);
    if text.ends_with('\n') {
        updated.push_str(line_ending);
    }

    if updated == text {
        return Ok(false);
    }
    ensure_backup(&gi_path);
    fs::write(&gi_path, updated).map_err(|e| format!("Failed to write gameinfo.gi: {e}"))?;
    Ok(true)
}

fn has_addons_search_path(text: &str) -> bool {
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("//") {
            continue;
        }
        let tokens: Vec<&str> = trimmed.split_whitespace().collect();
        if tokens.len() >= 2 && tokens[0] == "Game" && tokens[1] == "citadel/addons" {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gameinfo_mount_priority_and_legacy_outline_cleanup() {
        let tmp = std::env::temp_dir().join("customlock_plus_gi_test");
        let cit = tmp.join("game").join("citadel");
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&cit).unwrap();

        let sample = "\"GameInfo\"\r\n{\r\n\tFileSystem\r\n\t{\r\n\t\tSearchPaths\r\n\t\t{\r\n\t\t\tGame\t\t\t\tcitadel/addons_other\r\n\t\t\tMod\t\t\t\tcitadel\r\n\t\t\tGame\t\t\t\tcitadel\r\n\t\t}\r\n\t}\r\n\tConVars\r\n\t{\r\n\t\t\"fps_max\"\t\"400\"\r\n\t\t// CustomLock+ outlines start\r\n\t\t\"r_citadel_selection_outline2_width\" \"11.0\"\r\n\t\t// CustomLock+ outlines end\r\n\t}\r\n}\r\n";
        let gi = cit.join("gameinfo.gi");
        fs::write(&gi, sample).unwrap();

        assert!(ensure_addons_mounted(&tmp).unwrap());
        let after_mount = fs::read_to_string(&gi).unwrap();
        let addons_pos = after_mount.find("citadel/addons\r\n").unwrap();
        let other_pos = after_mount.find("citadel/addons_other").unwrap();
        assert!(addons_pos < other_pos, "citadel/addons must mount before other addon dirs");

        assert!(strip_legacy_outline_convars(&tmp).unwrap());
        let after_clean = fs::read_to_string(&gi).unwrap();
        assert!(!after_clean.contains("CustomLock+ outlines"));
        assert!(!after_clean.contains("r_citadel_selection_outline2_width"));
        assert!(after_clean.contains("\"fps_max\"\t\"400\""));
        assert!(!strip_legacy_outline_convars(&tmp).unwrap());

        let _ = fs::remove_dir_all(&tmp);
    }
}
