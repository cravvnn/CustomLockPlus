//! Conflict scanner & non-destructive mover (`addons/` <-> `addons_disabled/`).

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::manager::steam::{addons_dir, addons_disabled_dir};
use crate::mods::builder::{plan_mod_paths, MANIFEST_PATH};
use crate::mods::config::ModConfig;
use crate::source2::vpk::VpkPackage;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictEntry {
    pub vpk_name: String,
    pub mod_id: String,
    pub mod_label: String,
    pub overlap_count: usize,
    pub loads_before_ours: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisabledModInfo {
    pub vpk_name: String,
    pub size_bytes: u64,
}

/// Find CustomLock+'s own managed VPK inside `game/citadel/addons/` by checking for `MANIFEST_PATH`.
pub fn find_managed_vpk(deadlock_root: &Path) -> Option<(PathBuf, Option<ModConfig>)> {
    let dir = addons_dir(deadlock_root);
    let entries = fs::read_dir(&dir).ok()?;
    let mut vpks: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| is_dir_vpk(p))
        .collect();
    vpks.sort();

    for path in vpks {
        if let Ok(pkg) = VpkPackage::open(&path) {
            if pkg.contains(MANIFEST_PATH) {
                let cfg = pkg
                    .read(MANIFEST_PATH)
                    .ok()
                    .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                    .and_then(|v| serde_json::from_value::<ModConfig>(v.get("config")?.clone()).ok());
                return Some((path, cfg));
            }
        }
    }
    None
}

/// Pick the lowest free `pakNN_dir.vpk` slot (01..99), preferring our existing slot if present.
pub fn choose_target_vpk_path(deadlock_root: &Path) -> PathBuf {
    if let Some((existing, _)) = find_managed_vpk(deadlock_root) {
        return existing;
    }
    let dir = addons_dir(deadlock_root);
    for n in 1..=99 {
        let candidate = dir.join(format!("pak{n:02}_dir.vpk"));
        if !candidate.exists() {
            return candidate;
        }
    }
    dir.join("pak99_dir.vpk")
}

/// Scan all non-managed `pak*_dir.vpk` files in `citadel/addons/` for overlapping asset paths.
pub fn scan_conflicts(
    deadlock_root: &Path,
    game_vpk: &VpkPackage,
    cfg: &ModConfig,
) -> Vec<ConflictEntry> {
    let dir = addons_dir(deadlock_root);
    let Ok(read_dir) = fs::read_dir(&dir) else {
        return Vec::new();
    };

    let our_vpk_name = find_managed_vpk(deadlock_root)
        .and_then(|(p, _)| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| {
            choose_target_vpk_path(deadlock_root)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        });
    let our_slot = extract_pak_slot(&our_vpk_name);

    let planned = plan_mod_paths(game_vpk, cfg);
    let mod_sets: Vec<(&str, &str, HashSet<&str>)> = planned
        .iter()
        .map(|s| {
            (
                s.mod_id.as_str(),
                s.label.as_str(),
                s.paths.iter().map(|p| p.as_str()).collect(),
            )
        })
        .collect();

    let mut conflicts = Vec::new();
    let mut vpks: Vec<PathBuf> = read_dir
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| is_dir_vpk(p))
        .collect();
    vpks.sort();

    for path in vpks {
        let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            continue;
        };
        let Ok(pkg) = VpkPackage::open(&path) else {
            continue;
        };
        if pkg.contains(MANIFEST_PATH) {
            continue; // our own managed VPK
        }

        let other_slot = extract_pak_slot(&name);
        let loads_before = other_slot <= our_slot;
        for (mod_id, label, set) in &mod_sets {
            let overlap = pkg.entries.keys().filter(|k| set.contains(k.as_str())).count();
            if overlap > 0 {
                conflicts.push(ConflictEntry {
                    vpk_name: name.clone(),
                    mod_id: (*mod_id).to_string(),
                    mod_label: (*label).to_string(),
                    overlap_count: overlap,
                    loads_before_ours: loads_before,
                });
            }
        }
    }

    conflicts
}

/// Safely move CustomLock+'s managed VPK into `pak01_dir.vpk` (highest Source 2 priority),
/// relocating any existing `pak01_dir.vpk` (plus its numbered companion archives) to the lowest
/// free `pakNN` slot so both mods stay active without losing anything.
pub fn prioritize_managed_vpk(
    deadlock_root: &Path,
) -> Result<(String, Option<(String, String)>), String> {
    let dir = addons_dir(deadlock_root);
    let Some((our_path, _)) = find_managed_vpk(deadlock_root) else {
        return Err("No CustomLock+ VPK is installed yet.".into());
    };
    let our_name = our_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if our_name.eq_ignore_ascii_case("pak01_dir.vpk") {
        return Ok(("pak01_dir.vpk".into(), None));
    }

    let pak01_path = dir.join("pak01_dir.vpk");
    let mut relocated = None;

    if pak01_path.exists() {
        // Pick the lowest free slot (02..99) to relocate the previous pak01 mod cleanly
        let mut free_slot = None;
        for n in 2..=99 {
            let cand = dir.join(format!("pak{n:02}_dir.vpk"));
            if !cand.exists() {
                free_slot = Some(n);
                break;
            }
        }
        let slot = free_slot.ok_or_else(|| "No free pakNN slot available in addons.".to_string())?;
        let new_prefix = format!("pak{slot:02}");
        rename_vpk_family(&dir, "pak01", &new_prefix)?;
        relocated = Some(("pak01_dir.vpk".to_string(), format!("{new_prefix}_dir.vpk")));
    }

    let our_prefix = our_name.strip_suffix("_dir.vpk").unwrap_or(&our_name);
    rename_vpk_family(&dir, our_prefix, "pak01")?;
    Ok(("pak01_dir.vpk".into(), relocated))
}

fn rename_vpk_family(dir: &Path, old_prefix: &str, new_prefix: &str) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| e.to_string())?;
    let mut to_rename: Vec<(PathBuf, PathBuf)> = Vec::new();
    let old_prefix_underscore = format!("{old_prefix}_");
    for entry in entries.filter_map(|e| e.ok()) {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with(&old_prefix_underscore) && name.ends_with(".vpk") {
            let suffix = &name[old_prefix.len()..];
            let new_name = format!("{new_prefix}{suffix}");
            to_rename.push((dir.join(&name), dir.join(new_name)));
        }
    }
    let mut renamed: Vec<(PathBuf, PathBuf)> = Vec::new();
    for (from, to) in to_rename {
        if let Err(e) = fs::rename(&from, &to) {
            for (orig_from, orig_to) in renamed.into_iter().rev() {
                let _ = fs::rename(&orig_to, &orig_from);
            }
            return Err(format!(
                "Failed to rename {} to {}: {e}",
                from.display(),
                to.display()
            ));
        }
        renamed.push((from, to));
    }
    Ok(())
}

/// Move a conflicting VPK (plus any numbered archive companions `pakXX_000.vpk`) to `addons_disabled/`.
pub fn disable_conflicting_vpk(deadlock_root: &Path, vpk_name: &str) -> Result<Vec<String>, String> {
    let src_dir = addons_dir(deadlock_root);
    let dst_dir = addons_disabled_dir(deadlock_root);
    fs::create_dir_all(&dst_dir).map_err(|e| format!("Failed to create addons_disabled: {e}"))?;

    let prefix = vpk_name.strip_suffix("_dir.vpk").unwrap_or(vpk_name);
    let mut moved = Vec::new();
    let entries = fs::read_dir(&src_dir).map_err(|e| e.to_string())?;
    for entry in entries.filter_map(|e| e.ok()) {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == vpk_name
            || (name.starts_with(&format!("{prefix}_")) && name.ends_with(".vpk"))
        {
            let from = src_dir.join(&name);
            let to = dst_dir.join(&name);
            fs::rename(&from, &to)
                .map_err(|e| format!("Failed to move {name} to addons_disabled: {e}"))?;
            moved.push(name);
        }
    }
    Ok(moved)
}

/// Restore a previously disabled VPK from `addons_disabled/` back into `addons/`.
pub fn restore_disabled_vpk(deadlock_root: &Path, vpk_name: &str) -> Result<Vec<String>, String> {
    let src_dir = addons_disabled_dir(deadlock_root);
    let dst_dir = addons_dir(deadlock_root);
    fs::create_dir_all(&dst_dir).map_err(|e| e.to_string())?;

    let prefix = vpk_name.strip_suffix("_dir.vpk").unwrap_or(vpk_name);
    let mut moved = Vec::new();
    if let Ok(entries) = fs::read_dir(&src_dir) {
        for entry in entries.filter_map(|e| e.ok()) {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name == vpk_name
                || (name.starts_with(&format!("{prefix}_")) && name.ends_with(".vpk"))
            {
                let from = src_dir.join(&name);
                let to = dst_dir.join(&name);
                fs::rename(&from, &to)
                    .map_err(|e| format!("Failed to restore {name} to addons: {e}"))?;
                moved.push(name);
            }
        }
    }
    Ok(moved)
}

pub fn list_disabled_vpks(deadlock_root: &Path) -> Vec<DisabledModInfo> {
    let dir = addons_disabled_dir(deadlock_root);
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out: Vec<DisabledModInfo> = entries
        .filter_map(|e| e.ok())
        .filter(|e| is_dir_vpk(&e.path()))
        .map(|e| DisabledModInfo {
            vpk_name: e.file_name().to_string_lossy().into_owned(),
            size_bytes: e.metadata().map(|m| m.len()).unwrap_or(0),
        })
        .collect();
    out.sort_by(|a, b| a.vpk_name.cmp(&b.vpk_name));
    out
}

fn is_dir_vpk(p: &Path) -> bool {
    p.is_file()
        && p.file_name()
            .and_then(|n| n.to_str())
            .map(|n| n.to_ascii_lowercase().ends_with("_dir.vpk"))
            .unwrap_or(false)
}

fn extract_pak_slot(name: &str) -> u32 {
    let lower = name.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("pak") {
        if let Some(num) = rest.strip_suffix("_dir.vpk") {
            if let Ok(n) = num.parse::<u32>() {
                return n;
            }
        }
    }
    999
}
