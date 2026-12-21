//! Safe, idempotent `gameinfo.gi` manager ensuring `Game citadel/addons` is mounted above
//! `Game citadel` (and other addon paths). Handles read-only `gameinfo.gi` files cleanly
//! and never injects `ConVars` into `gameinfo.gi`.

use std::fs;
use std::io::Write;
use std::path::Path;

use crate::manager::steam::citadel_dir;

const OUTLINE_START_MARKER: &str = "// CustomLock+ outlines start";
const OUTLINE_END_MARKER: &str = "// CustomLock+ outlines end";

/// Check whether `game/citadel/gameinfo.gi` already mounts `citadel/addons` ABOVE `citadel`.
pub fn is_addons_mounted(deadlock_root: &Path) -> Result<bool, String> {
    let path = citadel_dir(deadlock_root).join("gameinfo.gi");
    let text =
        fs::read_to_string(&path).map_err(|e| format!("Failed to read gameinfo.gi: {e}"))?;
    Ok(has_addons_mounted_above_citadel(&text))
}

/// Return whether `gameinfo.gi` currently has the OS read-only attribute set.
pub fn is_gameinfo_readonly(deadlock_root: &Path) -> bool {
    let path = citadel_dir(deadlock_root).join("gameinfo.gi");
    fs::metadata(path)
        .map(|m| m.permissions().readonly())
        .unwrap_or(false)
}

/// Extract active lines inside `SearchPaths { ... }` for redacted diagnostics.
pub fn read_search_paths_summary(deadlock_root: &Path) -> Vec<String> {
    let path = citadel_dir(deadlock_root).join("gameinfo.gi");
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut in_sp = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if !in_sp {
            if trimmed == "SearchPaths" {
                in_sp = true;
            }
            continue;
        }
        if trimmed == "}" {
            break;
        }
        if trimmed.is_empty() || trimmed == "{" || trimmed.starts_with("//") {
            continue;
        }
        out.push(trimmed.split_whitespace().collect::<Vec<_>>().join(" "));
    }
    out
}

fn ensure_backup(gi_path: &Path) {
    let backup = gi_path.with_extension("gi.customlock_backup");
    if !backup.exists() {
        let _ = fs::copy(gi_path, &backup);
    }
}

/// Atomically write `gameinfo.gi`, temporarily clearing and restoring read-only attributes if needed.
fn write_gameinfo_safely(gi_path: &Path, content: &str) -> Result<(), String> {
    let was_readonly = fs::metadata(gi_path)
        .map(|m| m.permissions().readonly())
        .unwrap_or(false);

    if was_readonly {
        let mut perms = fs::metadata(gi_path)
            .map_err(|e| format!("Failed to inspect gameinfo.gi permissions: {e}"))?
            .permissions();
        perms.set_readonly(false);
        fs::set_permissions(gi_path, perms).map_err(|e| {
            format!("gameinfo.gi is read-only and could not be unlocked: {e}")
        })?;
    }

    let tmp_path = gi_path.with_extension("gi.customlock_tmp");
    let write_res = (|| -> std::io::Result<()> {
        {
            let mut f = fs::File::create(&tmp_path)?;
            f.write_all(content.as_bytes())?;
            f.sync_all()?;
        }
        fs::rename(&tmp_path, gi_path)?;
        Ok(())
    })();

    if write_res.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }

    if was_readonly {
        if let Ok(meta) = fs::metadata(gi_path) {
            let mut perms = meta.permissions();
            perms.set_readonly(true);
            let _ = fs::set_permissions(gi_path, perms);
        }
    }

    write_res.map_err(|e| format!("Failed to write gameinfo.gi: {e}"))
}

/// Ensure `Game citadel/addons` is present at top priority inside `SearchPaths {` (above
/// `Game citadel`, `Mod citadel`, and other `citadel/` addon paths). Preserves all other lines,
/// handles read-only `gameinfo.gi`, and makes a one-time backup before modifying.
pub fn ensure_addons_mounted(deadlock_root: &Path) -> Result<bool, String> {
    let gi_path = citadel_dir(deadlock_root).join("gameinfo.gi");
    let text = fs::read_to_string(&gi_path)
        .map_err(|e| format!("Failed to read gameinfo.gi: {e}"))?;

    if has_addons_mounted_above_citadel(&text) {
        return Ok(false);
    }

    ensure_backup(&gi_path);

    let line_ending = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(|l| l.to_string()).collect();

    // Remove any misplaced `Game citadel/addons` line sitting below `Game citadel` first
    let mut in_sp = false;
    lines.retain(|line| {
        let trimmed = line.trim();
        if trimmed == "SearchPaths" {
            in_sp = true;
            return true;
        }
        if in_sp {
            if trimmed == "}" {
                in_sp = false;
                return true;
            }
            if !trimmed.starts_with("//") {
                let tokens: Vec<&str> = trimmed.split_whitespace().collect();
                if tokens.len() >= 2 && tokens[0] == "Game" && tokens[1] == "citadel/addons" {
                    return false;
                }
            }
        }
        true
    });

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

    write_gameinfo_safely(&gi_path, &updated)?;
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
    write_gameinfo_safely(&gi_path, &updated)?;
    Ok(true)
}

fn has_addons_mounted_above_citadel(text: &str) -> bool {
    let mut in_search_paths = false;
    let mut addons_line: Option<usize> = None;
    let mut first_base_citadel: Option<usize> = None;

    for (idx, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if !in_search_paths {
            if trimmed == "SearchPaths" {
                in_search_paths = true;
            }
            continue;
        }
        if trimmed == "}" {
            break;
        }
        if trimmed.starts_with("//") {
            continue;
        }
        let tokens: Vec<&str> = trimmed.split_whitespace().collect();
        if tokens.len() < 2 {
            continue;
        }
        if tokens[0] == "Game" && tokens[1] == "citadel/addons" && addons_line.is_none() {
            addons_line = Some(idx);
        } else if (tokens[0] == "Game" || tokens[0] == "Mod")
            && tokens[1] == "citadel"
            && first_base_citadel.is_none()
        {
            first_base_citadel = Some(idx);
        }
    }

    match (addons_line, first_base_citadel) {
        (Some(a), Some(c)) => a < c,
        (Some(_), None) => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gameinfo_mount_priority_readonly_and_legacy_outline_cleanup() {
        let tmp = std::env::temp_dir().join("customlock_plus_gi_test");
        let cit = tmp.join("game").join("citadel");
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&cit).unwrap();

        // Start with misplaced citadel/addons BELOW Game citadel + readonly attribute + legacy outline block
        let sample = "\"GameInfo\"\r\n{\r\n\tFileSystem\r\n\t{\r\n\t\tSearchPaths\r\n\t\t{\r\n\t\t\tGame\t\t\t\tcitadel/addons_other\r\n\t\t\tMod\t\t\t\tcitadel\r\n\t\t\tGame\t\t\t\tcitadel\r\n\t\t\tGame\t\t\t\tcitadel/addons\r\n\t\t}\r\n\t}\r\n\tConVars\r\n\t{\r\n\t\t\"fps_max\"\t\"400\"\r\n\t\t// CustomLock+ outlines start\r\n\t\t\"r_citadel_selection_outline2_width\" \"11.0\"\r\n\t\t// CustomLock+ outlines end\r\n\t}\r\n}\r\n";
        let gi = cit.join("gameinfo.gi");
        fs::write(&gi, sample).unwrap();

        // Mark read-only to verify seamless read-only preservation
        let mut perms = fs::metadata(&gi).unwrap().permissions();
        perms.set_readonly(true);
        fs::set_permissions(&gi, perms).unwrap();

        assert!(!is_addons_mounted(&tmp).unwrap(), "addons below citadel must count as unmounted");
        assert!(ensure_addons_mounted(&tmp).unwrap());
        assert!(is_addons_mounted(&tmp).unwrap());
        assert!(is_gameinfo_readonly(&tmp), "readonly bit must be restored");

        let after_mount = fs::read_to_string(&gi).unwrap();
        let addons_pos = after_mount.find("citadel/addons\r\n").unwrap();
        let other_pos = after_mount.find("citadel/addons_other").unwrap();
        assert!(addons_pos < other_pos, "citadel/addons must mount before other addon dirs");
        assert_eq!(after_mount.matches("citadel/addons\r\n").count(), 1, "misplaced duplicate removed");
        assert_eq!(after_mount.matches("citadel/addons_other").count(), 1, "other addon path preserved");

        assert!(strip_legacy_outline_convars(&tmp).unwrap());
        let after_clean = fs::read_to_string(&gi).unwrap();
        assert!(!after_clean.contains("CustomLock+ outlines"));
        assert!(!after_clean.contains("r_citadel_selection_outline2_width"));
        assert!(after_clean.contains("\"fps_max\"\t\"400\""));
        assert!(!strip_legacy_outline_convars(&tmp).unwrap());

        // Clear readonly before cleanup
        let mut perms = fs::metadata(&gi).unwrap().permissions();
        perms.set_readonly(false);
        let _ = fs::set_permissions(&gi, perms);
        let _ = fs::remove_dir_all(&tmp);
    }
}
