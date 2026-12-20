//! 12-step snapshot Restore / Undo history stored under `%APPDATA%/CustomLockPlus/history/`.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::Local;
use serde::{Deserialize, Serialize};

use crate::manager::conflicts::{find_managed_vpk, restore_disabled_vpk};
use crate::manager::gameinfo::sync_outline_convars;
use crate::manager::steam::addons_dir;
use crate::mods::config::OutlinesSetting;

const MAX_HISTORY: usize = 12;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: String,
    pub timestamp: String,
    pub action: String,
    pub summary: String,
    pub had_vpk: bool,
    pub vpk_name: Option<String>,
    pub disabled_vpks_moved: Vec<String>,
}

pub fn history_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("CustomLockPlus").join("history")
}

pub fn list_history() -> Vec<HistoryEntry> {
    list_history_in(&history_dir())
}

fn list_history_in(dir: &Path) -> Vec<HistoryEntry> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut items: Vec<HistoryEntry> = entries
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .filter_map(|e| {
            let meta = fs::read_to_string(e.path().join("meta.json")).ok()?;
            serde_json::from_str::<HistoryEntry>(&meta).ok()
        })
        .collect();
    items.sort_by(|a, b| b.id.cmp(&a.id));
    items
}

/// Snapshot the currently installed managed VPK before an operation (Apply, Remove All, or Disable Conflict).
pub fn record_snapshot(
    deadlock_root: &Path,
    action: &str,
    summary: &str,
    disabled_vpks_moved: Vec<String>,
) -> Result<HistoryEntry, String> {
    let now = Local::now();
    let id = now.format("%Y%m%d_%H%M%S_%3f").to_string();
    let snap_dir = history_dir().join(&id);
    fs::create_dir_all(&snap_dir).map_err(|e| format!("Failed to create snapshot dir: {e}"))?;

    let (had_vpk, vpk_name) = if let Some((vpk_path, _)) = find_managed_vpk(deadlock_root) {
        let name = vpk_path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        fs::copy(&vpk_path, snap_dir.join("backup.vpk"))
            .map_err(|e| format!("Failed to snapshot managed VPK: {e}"))?;
        (true, Some(name))
    } else {
        (false, None)
    };

    let entry = HistoryEntry {
        id: id.clone(),
        timestamp: now.format("%b %d, %I:%M %p").to_string(),
        action: action.to_string(),
        summary: summary.to_string(),
        had_vpk,
        vpk_name,
        disabled_vpks_moved,
    };

    let meta_json = serde_json::to_string_pretty(&entry).map_err(|e| e.to_string())?;
    fs::write(snap_dir.join("meta.json"), meta_json).map_err(|e| e.to_string())?;

    prune_history();
    Ok(entry)
}

/// Restore a previous snapshot, rewinding the timeline by removing the restored snapshot and
/// all newer snapshots above it.
pub fn restore_snapshot(deadlock_root: &Path, snapshot_id: &str) -> Result<HistoryEntry, String> {
    restore_snapshot_in(&history_dir(), deadlock_root, snapshot_id)
}

fn restore_snapshot_in(
    hist_dir: &Path,
    deadlock_root: &Path,
    snapshot_id: &str,
) -> Result<HistoryEntry, String> {
    let snap_dir = hist_dir.join(snapshot_id);
    let meta_raw = fs::read_to_string(snap_dir.join("meta.json"))
        .map_err(|_| format!("Snapshot {snapshot_id} not found"))?;
    let entry: HistoryEntry = serde_json::from_str(&meta_raw).map_err(|e| e.to_string())?;

    // Collect this snapshot and every newer snapshot above it so we unwind cleanly
    let all = list_history_in(hist_dir);
    let to_unwind: Vec<HistoryEntry> = all
        .into_iter()
        .filter(|h| h.id.as_str() >= snapshot_id)
        .collect();

    // Remove current managed VPK if any
    if let Some((cur, _)) = find_managed_vpk(deadlock_root) {
        let _ = fs::remove_file(&cur);
    }

    // Restore snapshotted VPK if there was one
    if entry.had_vpk {
        let target_name = entry
            .vpk_name
            .clone()
            .unwrap_or_else(|| "pak01_dir.vpk".to_string());
        let addons = addons_dir(deadlock_root);
        fs::create_dir_all(&addons).map_err(|e| e.to_string())?;
        fs::copy(snap_dir.join("backup.vpk"), addons.join(&target_name))
            .map_err(|e| format!("Failed to restore backup VPK: {e}"))?;
    }

    // Bring back any conflicting VPKs moved during this snapshot or any newer unwound snapshot
    for step in &to_unwind {
        for moved_name in &step.disabled_vpks_moved {
            if moved_name.ends_with("_dir.vpk") {
                let _ = restore_disabled_vpk(deadlock_root, moved_name);
            }
        }
    }

    // Keep gameinfo.gi outline ConVars in sync with whatever VPK state was just restored
    let restored_outlines = find_managed_vpk(deadlock_root)
        .and_then(|(_, cfg)| cfg)
        .map(|c| c.outlines)
        .unwrap_or(OutlinesSetting {
            enabled: false,
            style: "clean".into(),
            width: None,
            enemy_hex: "#FFFF00".into(),
            enemy_brightness: 100,
            ally_hex: "#00FFFF".into(),
            ally_brightness: 100,
        });
    let _ = sync_outline_convars(deadlock_root, &restored_outlines);

    // Prune the restored entry and all newer entries above it from history
    for step in &to_unwind {
        let _ = fs::remove_dir_all(hist_dir.join(&step.id));
    }

    Ok(entry)
}

fn prune_history() {
    let mut items = list_history();
    if items.len() > MAX_HISTORY {
        for old in items.drain(MAX_HISTORY..) {
            let _ = fs::remove_dir_all(history_dir().join(old.id));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_restore_prunes_newer_snapshots() {
        let tmp = std::env::temp_dir().join("customlock_plus_hist_test");
        let hist = tmp.join("history");
        let game = tmp.join("deadlock");
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(hist.join("20261220_100000_000")).unwrap();
        fs::create_dir_all(hist.join("20261220_110000_000")).unwrap();
        fs::create_dir_all(hist.join("20261220_120000_000")).unwrap();
        fs::create_dir_all(game.join("game").join("citadel").join("addons")).unwrap();

        for (id, sum) in [
            ("20261220_100000_000", "oldest"),
            ("20261220_110000_000", "middle"),
            ("20261220_120000_000", "newest"),
        ] {
            let e = HistoryEntry {
                id: id.into(),
                timestamp: "Dec 20".into(),
                action: "Apply".into(),
                summary: sum.into(),
                had_vpk: false,
                vpk_name: None,
                disabled_vpks_moved: Vec::new(),
            };
            fs::write(
                hist.join(id).join("meta.json"),
                serde_json::to_string(&e).unwrap(),
            )
            .unwrap();
        }

        // Restoring the middle snapshot removes middle + newest, leaving only oldest
        restore_snapshot_in(&hist, &game, "20261220_110000_000").unwrap();
        let remaining = list_history_in(&hist);
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].id, "20261220_100000_000");

        let _ = fs::remove_dir_all(&tmp);
    }
}
