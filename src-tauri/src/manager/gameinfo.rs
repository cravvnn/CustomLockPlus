//! Safe, idempotent `gameinfo.gi` manager ensuring `Game citadel/addons` is mounted above
//! `Game citadel` (and other addon paths), plus reversible `ConVars` for hero outline thickness.

use std::fs;
use std::path::Path;

use crate::manager::steam::citadel_dir;
use crate::mods::config::OutlinesSetting;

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

/// Sync CustomLock+'s managed outline ConVars block inside `gameinfo.gi`'s `ConVars { ... }`.
/// Passes `Some(width_px)` (`1.5..=14.0`) to enable, or `None` to remove our managed block cleanly.
pub fn sync_outline_convars_by_width(
    deadlock_root: &Path,
    width_px: Option<f32>,
) -> Result<bool, String> {
    let gi_path = citadel_dir(deadlock_root).join("gameinfo.gi");
    if !gi_path.exists() {
        return Ok(false);
    }
    let text = fs::read_to_string(&gi_path)
        .map_err(|e| format!("Failed to read gameinfo.gi: {e}"))?;
    let line_ending = if text.contains("\r\n") { "\r\n" } else { "\n" };

    // Strip any previously managed CustomLock+ outline block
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

    if let Some(raw_w) = width_px {
        let w = raw_w.clamp(1.5, 14.0);
        // Push thick outlines fully exterior (1.0) with low fade_pow so the full pixel width stays solid.
        let (offset, fade_pow) = if w <= 3.5 {
            ("0.35", "0.75")
        } else if w <= 8.5 {
            ("1.0", "0.25")
        } else {
            ("1.0", "0.15")
        };

        // Locate closing `}` of the top-level `ConVars { ... }` block
        let mut in_convars = false;
        let mut depth: i32 = 0;
        let mut closing_idx = None;
        for (i, line) in lines.iter().enumerate() {
            let trimmed = line.trim();
            if !in_convars {
                if trimmed == "ConVars" {
                    in_convars = true;
                }
                continue;
            }
            let code = trimmed.split("//").next().unwrap_or("");
            for ch in code.chars() {
                if ch == '{' {
                    depth += 1;
                } else if ch == '}' {
                    depth -= 1;
                    if depth == 0 {
                        closing_idx = Some(i);
                        break;
                    }
                }
            }
            if closing_idx.is_some() {
                break;
            }
        }

        if let Some(idx) = closing_idx {
            let block = vec![
                format!("\t\t{OUTLINE_START_MARKER}"),
                "\t\t\"r_citadel_npr_outlines\" \"1\"".to_string(),
                "\t\t\"citadel_player_outline_enemies\" \"1\"".to_string(),
                "\t\t\"citadel_player_outline_allies\" \"1\"".to_string(),
                "\t\t\"citadel_player_outline_fade_range_max\" \"5000\"".to_string(),
                "\t\t\"citadel_player_outline_fade_at_min\" \"1\"".to_string(),
                format!("\t\t\"r_citadel_selection_outline2_width\" \"{w:.1}\""),
                format!("\t\t\"r_citadel_selection_outline2_offset\" \"{offset}\""),
                format!("\t\t\"r_citadel_selection_outline2_fade_pow\" \"{fade_pow}\""),
                "\t\t\"r_citadel_selection_outline2_alpha\" \"255\"".to_string(),
                format!("\t\t{OUTLINE_END_MARKER}"),
            ];
            for (offset_i, entry) in block.into_iter().enumerate() {
                lines.insert(idx + offset_i, entry);
            }
        }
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

pub fn sync_outline_convars(
    deadlock_root: &Path,
    outlines: &OutlinesSetting,
) -> Result<bool, String> {
    if outlines.enabled {
        sync_outline_convars_by_width(deadlock_root, Some(outlines.effective_width()))
    } else {
        sync_outline_convars_by_width(deadlock_root, None)
    }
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
    fn test_gameinfo_mount_priority_and_outline_convars_roundtrip() {
        let tmp = std::env::temp_dir().join("customlock_plus_gi_test");
        let cit = tmp.join("game").join("citadel");
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&cit).unwrap();

        let sample = "\"GameInfo\"\r\n{\r\n\tFileSystem\r\n\t{\r\n\t\tSearchPaths\r\n\t\t{\r\n\t\t\tGame\t\t\t\tcitadel/addons_other\r\n\t\t\tMod\t\t\t\tcitadel\r\n\t\t\tGame\t\t\t\tcitadel\r\n\t\t}\r\n\t}\r\n\tConVars\r\n\t{\r\n\t\t\"rate\"\r\n\t\t{\r\n\t\t\t\"default\"\t\"786432\"\r\n\t\t}\r\n\t\t\"fps_max\"\t\"400\"\r\n\t}\r\n}\r\n";
        let gi = cit.join("gameinfo.gi");
        fs::write(&gi, sample).unwrap();

        assert!(ensure_addons_mounted(&tmp).unwrap());
        let after_mount = fs::read_to_string(&gi).unwrap();
        let addons_pos = after_mount.find("citadel/addons\r\n").unwrap();
        let other_pos = after_mount.find("citadel/addons_other").unwrap();
        assert!(addons_pos < other_pos, "citadel/addons must mount before other addon dirs");

        assert!(sync_outline_convars_by_width(&tmp, Some(11.0)).unwrap());
        let after_heavy = fs::read_to_string(&gi).unwrap();
        assert!(after_heavy.contains("\"r_citadel_selection_outline2_width\" \"11.0\""));
        assert!(after_heavy.contains("\"r_citadel_selection_outline2_offset\" \"1.0\""));
        assert!(after_heavy.contains("\"r_citadel_selection_outline2_fade_pow\" \"0.15\""));

        assert!(sync_outline_convars_by_width(&tmp, Some(2.5)).unwrap());
        let after_clean = fs::read_to_string(&gi).unwrap();
        assert!(after_clean.contains("\"r_citadel_selection_outline2_width\" \"2.5\""));
        assert!(!after_clean.contains("\"11.0\""));

        assert!(sync_outline_convars_by_width(&tmp, None).unwrap());
        let after_clear = fs::read_to_string(&gi).unwrap();
        assert_eq!(after_clear, after_mount);

        let _ = fs::remove_dir_all(&tmp);
    }
}
