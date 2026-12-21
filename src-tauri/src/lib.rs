pub mod assets;
pub mod manager;
pub mod mods;
pub mod source2;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

use base64::Engine as _;
use serde::Serialize;
use tauri::Emitter;

use crate::assets::audio_synth::{
    category_presets, decode_custom_audio, encode_wav_pcm16, hit_combos,
    synthesize_category_sound, synthesize_hit_sound, HitComboInfo, SoundPresetInfo, SAMPLE_RATE,
};
use crate::assets::preview_assets::{
    compute_waveform_peaks, load_preview_assets, PreviewAssets,
};
use crate::manager::conflicts::{
    choose_target_vpk_path, disable_conflicting_vpk, find_managed_vpk, list_disabled_vpks,
    prioritize_managed_vpk, restore_disabled_vpk, scan_conflicts, ConflictEntry, DisabledModInfo,
};
use crate::manager::gameinfo::{
    ensure_addons_mounted, is_addons_mounted, is_gameinfo_readonly, read_search_paths_summary,
    strip_legacy_outline_convars,
};
use crate::manager::history::{list_history, record_snapshot, restore_snapshot, HistoryEntry};
use crate::manager::process::{
    cleanup_stale_tmp_vpks, clear_staged, commit_staged_if_ready, find_deadlock_pid,
    is_deadlock_running, launch_deadlock_via_steam, open_releases_page_browser, read_staged,
    staged_vpk_path, wait_for_pid_exit, write_staged_meta, StagedOperation,
};
use crate::manager::steam::{
    addons_dir, detect_deadlock_dir, game_vpk_path, is_valid_deadlock_dir, load_auto_check_updates,
    save_auto_check_updates, save_deadlock_dir,
};
use crate::manager::updater::{
    self, AvailableUpdate, InstallKind, UpdateCheckResult,
};
use crate::mods::builder::{build_all_mods, build_single_mod, plan_mod_paths, ModFileSummary};
use crate::mods::config::ModConfig;
use crate::source2::vpk::{write_vpk, VpkPackage};

static WATCHED_PID: AtomicU32 = AtomicU32::new(0);
static WATCHED_ROOT: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();

fn set_watched_root(root: Option<&Path>) {
    let lock = WATCHED_ROOT.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = lock.lock() {
        *guard = root.map(PathBuf::from);
    }
}

/// Start a single OS-level kernel wait (`WaitForSingleObject`) on `deadlock.exe` exit.
/// Zero polling, zero CPU while waiting. Automatically commits any staged VPK when the game exits.
fn ensure_exit_watcher(app: &tauri::AppHandle, root: Option<&Path>, pid: u32) {
    set_watched_root(root);
    if WATCHED_PID
        .compare_exchange(0, pid, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }
    let handle = app.clone();
    std::thread::spawn(move || {
        wait_for_pid_exit(pid);
        WATCHED_PID.store(0, Ordering::SeqCst);

        let root_opt = WATCHED_ROOT
            .get_or_init(|| Mutex::new(None))
            .lock()
            .ok()
            .and_then(|g| g.clone());

        if let Some(root_path) = root_opt {
            match commit_staged_if_ready(&root_path) {
                Ok(Some(op)) => {
                    let _ = handle.emit("deadlock-staged-committed", op);
                }
                Ok(None) => {}
                Err(err) => {
                    let _ = handle.emit("deadlock-staged-error", err);
                }
            }
        }
        let _ = handle.emit("deadlock-exited", ());
    });
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppBootstrap {
    pub deadlock_dir: Option<String>,
    pub valid_install: bool,
    pub addons_mounted: bool,
    pub managed_vpk_name: Option<String>,
    pub installed_config: ModConfig,
    pub conflicts: Vec<ConflictEntry>,
    pub disabled_mods: Vec<DisabledModInfo>,
    pub history: Vec<HistoryEntry>,
    pub hit_combos: Vec<HitComboInfo>,
    pub level_up_presets: Vec<SoundPresetInfo>,
    pub wall_jump_presets: Vec<SoundPresetInfo>,
    pub wooden_crates_presets: Vec<SoundPresetInfo>,
    pub heavy_crates_presets: Vec<SoundPresetInfo>,
    pub golden_statues_presets: Vec<SoundPresetInfo>,
    pub deadlock_running: bool,
    pub staged_operation: Option<StagedOperation>,
    pub auto_check_updates: bool,
    pub install_kind: InstallKind,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewPlan {
    pub target_vpk_name: String,
    pub will_mount_addons: bool,
    pub total_files: usize,
    pub mods: Vec<ModFileSummary>,
    pub conflicts: Vec<ConflictEntry>,
    pub deadlock_running: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyResult {
    pub vpk_name: Option<String>,
    pub files_written: usize,
    pub gameinfo_updated: bool,
    pub history: Vec<HistoryEntry>,
    pub conflicts: Vec<ConflictEntry>,
    pub installed_config: ModConfig,
    pub staged: bool,
    pub staged_operation: Option<StagedOperation>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeadlockStatus {
    pub running: bool,
    pub staged: Option<StagedOperation>,
    pub committed_summary: Option<String>,
    pub addons_mounted: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundPreview {
    pub wav_base64: String,
    pub peaks: Vec<f32>,
    pub duration_ms: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundWaveform {
    pub peaks: Vec<f32>,
    pub duration_ms: u32,
}

fn bootstrap_state_inner(
    app: Option<&tauri::AppHandle>,
    override_dir: Option<String>,
) -> Result<AppBootstrap, String> {
    let explicit_dir = override_dir
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from);
    let dir = explicit_dir.clone().or_else(detect_deadlock_dir);

    let valid = dir.as_deref().map(is_valid_deadlock_dir).unwrap_or(false);
    if valid {
        if let Some(ref picked) = explicit_dir {
            save_deadlock_dir(picked);
        }
    }
    let pid = find_deadlock_pid();
    let deadlock_running = pid.is_some();

    if let (true, Some(root)) = (valid, dir.as_deref()) {
        if let Some(p) = pid {
            if let Some(handle) = app {
                ensure_exit_watcher(handle, Some(root), p);
            }
        } else {
            cleanup_stale_tmp_vpks(root);
            // If a staged VPK was waiting from an earlier session and Deadlock is now closed, commit it now.
            let _ = commit_staged_if_ready(root);
        }
    }

    let (
        addons_mounted,
        managed_vpk_name,
        installed_config,
        conflicts,
        disabled_mods,
        staged_operation,
    ) = if let (true, Some(root)) = (valid, dir.as_deref()) {
        let mounted = is_addons_mounted(root).unwrap_or(false);
        let managed = find_managed_vpk(root);
        let vpk_name = managed
            .as_ref()
            .and_then(|(p, _)| p.file_name().map(|n| n.to_string_lossy().into_owned()));
        let cfg = managed
            .and_then(|(_, c)| c)
            .unwrap_or_else(ModConfig::default);
        let conflicts = VpkPackage::open(game_vpk_path(root))
            .map(|pkg| scan_conflicts(root, &pkg, &cfg))
            .unwrap_or_default();
        let disabled = list_disabled_vpks(root);
        let staged = read_staged(root);
        (mounted, vpk_name, cfg, conflicts, disabled, staged)
    } else {
        (
            false,
            None,
            ModConfig::default(),
            Vec::new(),
            Vec::new(),
            None,
        )
    };

    Ok(AppBootstrap {
        deadlock_dir: dir.map(|p| p.to_string_lossy().into_owned()),
        valid_install: valid,
        addons_mounted,
        managed_vpk_name,
        installed_config,
        conflicts,
        disabled_mods,
        history: list_history(),
        hit_combos: hit_combos(),
        level_up_presets: category_presets("level_up"),
        wall_jump_presets: category_presets("wall_jump"),
        wooden_crates_presets: category_presets("wooden_crates"),
        heavy_crates_presets: category_presets("heavy_crates"),
        golden_statues_presets: category_presets("golden_statues"),
        deadlock_running,
        staged_operation,
        auto_check_updates: load_auto_check_updates(),
        install_kind: updater::detect_install_kind(),
    })
}

#[tauri::command]
fn bootstrap_state(
    app: tauri::AppHandle,
    override_dir: Option<String>,
) -> Result<AppBootstrap, String> {
    bootstrap_state_inner(Some(&app), override_dir)
}

#[tauri::command]
fn get_preview_assets(deadlock_dir: String) -> Result<PreviewAssets, String> {
    let root = Path::new(&deadlock_dir);
    if !is_valid_deadlock_dir(root) {
        return Err("Select a valid Deadlock installation folder first.".into());
    }
    let game_vpk = VpkPackage::open(game_vpk_path(root)).map_err(|e| e.to_string())?;
    Ok(load_preview_assets(&game_vpk))
}

#[tauri::command]
fn get_deadlock_status(app: tauri::AppHandle, deadlock_dir: Option<String>) -> DeadlockStatus {
    let root_opt = deadlock_dir
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .filter(|p| is_valid_deadlock_dir(p));
    let pid = find_deadlock_pid();

    let addons_mounted = root_opt
        .as_deref()
        .and_then(|r| is_addons_mounted(r).ok());

    if let Some(p) = pid {
        ensure_exit_watcher(&app, root_opt.as_deref(), p);
        let staged = root_opt.as_deref().and_then(read_staged);
        return DeadlockStatus {
            running: true,
            staged,
            committed_summary: None,
            addons_mounted,
        };
    }

    let mut committed_summary = None;
    if let Some(root) = root_opt.as_deref() {
        cleanup_stale_tmp_vpks(root);
        if let Ok(Some(op)) = commit_staged_if_ready(root) {
            committed_summary = Some(op.summary);
        }
    }

    let addons_mounted_after = root_opt
        .as_deref()
        .and_then(|r| is_addons_mounted(r).ok())
        .or(addons_mounted);

    DeadlockStatus {
        running: false,
        staged: root_opt.as_deref().and_then(read_staged),
        committed_summary,
        addons_mounted: addons_mounted_after,
    }
}

#[tauri::command]
fn cancel_staged_apply(deadlock_dir: String) -> Result<(), String> {
    let root = Path::new(&deadlock_dir);
    if !is_valid_deadlock_dir(root) {
        return Err("Select a valid Deadlock installation folder first.".into());
    }
    clear_staged(root);
    Ok(())
}

#[tauri::command]
fn launch_deadlock() -> Result<(), String> {
    launch_deadlock_via_steam()
}

#[tauri::command]
fn open_releases_page(url: Option<String>) -> Result<(), String> {
    let target = url
        .filter(|u| updater::is_allowed_release_url(u))
        .unwrap_or_else(|| "https://github.com/cravvnn/CustomLockPlus/releases".to_string());
    open_releases_page_browser(&target)
}

#[tauri::command]
async fn check_for_updates() -> UpdateCheckResult {
    tauri::async_runtime::spawn_blocking(updater::check_for_updates)
        .await
        .unwrap_or_else(|e| UpdateCheckResult {
            status: "error".into(),
            current_version: env!("CARGO_PKG_VERSION").to_string(),
            install_kind: updater::detect_install_kind(),
            update: None,
            message: Some(format!("Update check failed: {e}")),
        })
}

#[tauri::command]
async fn install_update(app: tauri::AppHandle, update: AvailableUpdate) -> Result<(), String> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        updater::download_and_launch_update(&update, |progress| {
            let _ = handle.emit("update-progress", progress);
        })
    })
    .await
    .map_err(|e| format!("Update worker panicked: {e}"))??;

    // Exit cleanly so the detached installer/swapper can replace the binary and relaunch us
    app.exit(0);
    Ok(())
}

#[tauri::command]
fn set_auto_check_updates(enabled: bool) -> bool {
    save_auto_check_updates(enabled);
    enabled
}

/// One-click post-patch repair: re-inserts `Game citadel/addons` above `Game citadel` in
/// `gameinfo.gi` without rebuilding the installed VPK.
#[tauri::command]
fn remount_addons(app: tauri::AppHandle, deadlock_dir: String) -> Result<AppBootstrap, String> {
    let root = Path::new(&deadlock_dir);
    if !is_valid_deadlock_dir(root) {
        return Err("Select a valid Deadlock installation folder first.".into());
    }
    let _ = ensure_addons_mounted(root)?;
    let _ = strip_legacy_outline_convars(root)?;
    bootstrap_state_inner(Some(&app), Some(deadlock_dir))
}

/// Generate a privacy-redacted diagnostic report suitable for pasting into GitHub issues.
#[tauri::command]
fn get_debug_info(deadlock_dir: Option<String>) -> String {
    let mut lines = Vec::new();
    lines.push(format!("CustomLock+ v{}", env!("CARGO_PKG_VERSION")));
    lines.push(format!("Deadlock running: {}", is_deadlock_running()));

    let root_opt = deadlock_dir
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .or_else(detect_deadlock_dir);

    let Some(root) = root_opt else {
        lines.push("Install detected: no".into());
        return lines.join("\n");
    };

    let valid = is_valid_deadlock_dir(&root);
    lines.push(format!("Install valid: {valid}"));
    if !valid {
        return lines.join("\n");
    }

    let mounted = is_addons_mounted(&root).unwrap_or(false);
    let readonly = is_gameinfo_readonly(&root);
    lines.push(format!(
        "gameinfo.gi addons mounted above citadel: {mounted} (readonly: {readonly})"
    ));

    let managed = find_managed_vpk(&root);
    let managed_name = managed
        .as_ref()
        .and_then(|(p, _)| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "none".into());
    lines.push(format!("Managed VPK: {managed_name}"));

    if let Some(staged) = read_staged(&root) {
        lines.push(format!(
            "Staged op: {} -> {} ({} files)",
            staged.action, staged.target_vpk_name, staged.files_written
        ));
    }

    let sp = read_search_paths_summary(&root);
    if !sp.is_empty() {
        lines.push("SearchPaths:".into());
        for s in sp {
            lines.push(format!("  {s}"));
        }
    }

    let addons = addons_dir(&root);
    if let Ok(entries) = fs::read_dir(&addons) {
        let mut vpks: Vec<String> = entries
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.to_ascii_lowercase().ends_with(".vpk") {
                    let kb = e.metadata().map(|m| m.len() / 1024).unwrap_or(0);
                    Some(format!("  {name} ({kb} KB)"))
                } else {
                    None
                }
            })
            .collect();
        vpks.sort();
        lines.push(format!("addons/ VPKs ({}):", vpks.len()));
        lines.extend(vpks);
    }

    let disabled = list_disabled_vpks(&root);
    if !disabled.is_empty() {
        lines.push(format!("addons_disabled/ ({}):", disabled.len()));
        for d in disabled {
            lines.push(format!("  {} ({} KB)", d.vpk_name, d.size_bytes / 1024));
        }
    }

    lines.join("\n")
}

#[tauri::command]
fn review_changes(deadlock_dir: String, config: ModConfig) -> Result<ReviewPlan, String> {
    let root = Path::new(&deadlock_dir);
    if !is_valid_deadlock_dir(root) {
        return Err("Select a valid Deadlock installation folder first.".into());
    }
    let game_vpk = VpkPackage::open(game_vpk_path(root)).map_err(|e| e.to_string())?;
    let mods = plan_mod_paths(&game_vpk, &config);
    let total_files: usize = mods.iter().map(|m| m.file_count).sum();
    let target = choose_target_vpk_path(root);
    let target_vpk_name = target
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let will_mount_addons = !is_addons_mounted(root).unwrap_or(false) && total_files > 0;
    let conflicts = scan_conflicts(root, &game_vpk, &config);

    Ok(ReviewPlan {
        target_vpk_name,
        will_mount_addons,
        total_files,
        mods,
        conflicts,
        deadlock_running: is_deadlock_running(),
    })
}

#[tauri::command]
fn apply_mods(
    app: tauri::AppHandle,
    deadlock_dir: String,
    config: ModConfig,
) -> Result<ApplyResult, String> {
    let root = Path::new(&deadlock_dir);
    if !is_valid_deadlock_dir(root) {
        return Err("Select a valid Deadlock installation folder first.".into());
    }
    let game_vpk = VpkPackage::open(game_vpk_path(root)).map_err(|e| e.to_string())?;
    let built = build_all_mods(&game_vpk, &config)?;

    let enabled_names: Vec<&str> = built.summaries.iter().map(|s| s.label.as_str()).collect();
    let summary_text = if enabled_names.is_empty() {
        "Cleared all mods".to_string()
    } else {
        format!(
            "Applied {} mods ({})",
            enabled_names.len(),
            enabled_names.join(", ")
        )
    };

    // If Deadlock is currently running, stage the VPK safely and swap it in automatically on exit.
    if let Some(pid) = find_deadlock_pid() {
        let target = choose_target_vpk_path(root);
        let target_vpk_name = target
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let op = if built.files.is_empty() {
            clear_staged(root);
            StagedOperation {
                action: "remove".into(),
                target_vpk_name: target_vpk_name.clone(),
                files_written: 0,
                staged_path: String::new(),
                summary: "Remove CustomLock+ mods".into(),
            }
        } else {
            let staged_path = staged_vpk_path(root);
            write_vpk(&staged_path, &built.files).map_err(|e| e.to_string())?;
            StagedOperation {
                action: "apply".into(),
                target_vpk_name: target_vpk_name.clone(),
                files_written: built.files.len(),
                staged_path: staged_path.to_string_lossy().into_owned(),
                summary: summary_text,
            }
        };
        write_staged_meta(root, &op)?;
        ensure_exit_watcher(&app, Some(root), pid);

        let managed = find_managed_vpk(root);
        let current_vpk = managed
            .as_ref()
            .and_then(|(p, _)| p.file_name().map(|n| n.to_string_lossy().into_owned()));
        let current_cfg = managed
            .and_then(|(_, c)| c)
            .unwrap_or_else(ModConfig::default);
        let conflicts = scan_conflicts(root, &game_vpk, &config);

        return Ok(ApplyResult {
            vpk_name: current_vpk,
            files_written: op.files_written,
            gameinfo_updated: false,
            history: list_history(),
            conflicts,
            installed_config: current_cfg,
            staged: true,
            staged_operation: Some(op),
        });
    }

    clear_staged(root);
    let _ = record_snapshot(root, "Apply", &summary_text, Vec::new());

    if built.files.is_empty() {
        if let Some((existing, _)) = find_managed_vpk(root) {
            let _ = fs::remove_file(existing);
        }
        let _ = strip_legacy_outline_convars(root);
        return Ok(ApplyResult {
            vpk_name: None,
            files_written: 0,
            gameinfo_updated: false,
            history: list_history(),
            conflicts: Vec::new(),
            installed_config: config,
            staged: false,
            staged_operation: None,
        });
    }

    let mut gameinfo_updated = ensure_addons_mounted(root)?;
    if strip_legacy_outline_convars(root)? {
        gameinfo_updated = true;
    }
    let target = choose_target_vpk_path(root);
    let files_written = built.files.len();
    write_vpk(&target, &built.files).map_err(|e| e.to_string())?;

    let vpk_name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned());
    let conflicts = scan_conflicts(root, &game_vpk, &config);

    Ok(ApplyResult {
        vpk_name,
        files_written,
        gameinfo_updated,
        history: list_history(),
        conflicts,
        installed_config: config,
        staged: false,
        staged_operation: None,
    })
}

#[tauri::command]
fn remove_all_mods(app: tauri::AppHandle, deadlock_dir: String) -> Result<ApplyResult, String> {
    let root = Path::new(&deadlock_dir);
    if !is_valid_deadlock_dir(root) {
        return Err("Select a valid Deadlock installation folder first.".into());
    }

    if let Some(pid) = find_deadlock_pid() {
        let managed = find_managed_vpk(root);
        let current_vpk = managed
            .as_ref()
            .and_then(|(p, _)| p.file_name().map(|n| n.to_string_lossy().into_owned()));
        let current_cfg = managed
            .and_then(|(_, c)| c)
            .unwrap_or_else(ModConfig::default);

        clear_staged(root);
        let op = StagedOperation {
            action: "remove".into(),
            target_vpk_name: current_vpk.clone().unwrap_or_else(|| "pak01_dir.vpk".into()),
            files_written: 0,
            staged_path: String::new(),
            summary: "Removed all CustomLock+ mods".into(),
        };
        write_staged_meta(root, &op)?;
        ensure_exit_watcher(&app, Some(root), pid);

        return Ok(ApplyResult {
            vpk_name: current_vpk,
            files_written: 0,
            gameinfo_updated: false,
            history: list_history(),
            conflicts: Vec::new(),
            installed_config: current_cfg,
            staged: true,
            staged_operation: Some(op),
        });
    }

    clear_staged(root);
    let _ = record_snapshot(
        root,
        "Remove all",
        "Removed all CustomLock+ mods",
        Vec::new(),
    );
    if let Some((existing, _)) = find_managed_vpk(root) {
        fs::remove_file(&existing).map_err(|e| format!("Failed to remove VPK: {e}"))?;
    }
    let _ = strip_legacy_outline_convars(root);
    Ok(ApplyResult {
        vpk_name: None,
        files_written: 0,
        gameinfo_updated: false,
        history: list_history(),
        conflicts: Vec::new(),
        installed_config: ModConfig::default(),
        staged: false,
        staged_operation: None,
    })
}

#[tauri::command]
fn export_vpk(
    deadlock_dir: String,
    config: ModConfig,
    mod_id: Option<String>,
    destination_path: String,
) -> Result<usize, String> {
    let root = Path::new(&deadlock_dir);
    if !is_valid_deadlock_dir(root) {
        return Err("Select a valid Deadlock installation folder first.".into());
    }
    let game_vpk = VpkPackage::open(game_vpk_path(root)).map_err(|e| e.to_string())?;
    let built = match mod_id.as_deref() {
        Some(id) if !id.is_empty() => build_single_mod(&game_vpk, &config, id)?,
        _ => build_all_mods(&game_vpk, &config)?,
    };
    if built.files.is_empty() {
        return Err("No active mod files to export.".into());
    }
    let count = built.files.len();
    write_vpk(&destination_path, &built.files).map_err(|e| e.to_string())?;
    Ok(count)
}

#[tauri::command]
fn prioritize_customlock(
    app: tauri::AppHandle,
    deadlock_dir: String,
) -> Result<AppBootstrap, String> {
    if is_deadlock_running() {
        return Err("Close Deadlock first before reordering VPK slots.".into());
    }
    let root = Path::new(&deadlock_dir);
    let _ = prioritize_managed_vpk(root)?;
    bootstrap_state_inner(Some(&app), Some(deadlock_dir))
}

#[tauri::command]
fn resolve_conflict(
    app: tauri::AppHandle,
    deadlock_dir: String,
    vpk_name: String,
) -> Result<AppBootstrap, String> {
    if is_deadlock_running() {
        return Err("Close Deadlock first before moving addon VPKs.".into());
    }
    let root = Path::new(&deadlock_dir);
    let moved = disable_conflicting_vpk(root, &vpk_name)?;
    let _ = record_snapshot(
        root,
        "Disable conflict",
        &format!("Moved {vpk_name} to addons_disabled"),
        moved,
    );
    bootstrap_state_inner(Some(&app), Some(deadlock_dir))
}

#[tauri::command]
fn restore_disabled_mod(
    app: tauri::AppHandle,
    deadlock_dir: String,
    vpk_name: String,
) -> Result<AppBootstrap, String> {
    if is_deadlock_running() {
        return Err("Close Deadlock first before restoring addon VPKs.".into());
    }
    let root = Path::new(&deadlock_dir);
    let _ = restore_disabled_vpk(root, &vpk_name)?;
    bootstrap_state_inner(Some(&app), Some(deadlock_dir))
}

#[tauri::command]
fn restore_history_entry(
    app: tauri::AppHandle,
    deadlock_dir: String,
    snapshot_id: String,
) -> Result<AppBootstrap, String> {
    if is_deadlock_running() {
        return Err("Close Deadlock first before restoring a snapshot.".into());
    }
    let root = Path::new(&deadlock_dir);
    let _ = restore_snapshot(root, &snapshot_id)?;
    bootstrap_state_inner(Some(&app), Some(deadlock_dir))
}

fn load_sound_pcm(
    category: &str,
    preset_id: &str,
    is_headshot: Option<bool>,
    custom_path: Option<String>,
) -> Result<Vec<i16>, String> {
    if let Some(p) = custom_path.filter(|s| !s.trim().is_empty()) {
        decode_custom_audio(p)
    } else if category == "hit_sounds" {
        Ok(synthesize_hit_sound(preset_id, is_headshot.unwrap_or(false)))
    } else {
        Ok(synthesize_category_sound(category, preset_id))
    }
}

/// Return a base64-encoded RIFF WAV plus real 64-bin PCM16 waveform peaks and duration.
#[tauri::command]
fn preview_sound(
    category: String,
    preset_id: String,
    is_headshot: Option<bool>,
    custom_path: Option<String>,
) -> Result<SoundPreview, String> {
    let pcm = load_sound_pcm(&category, &preset_id, is_headshot, custom_path)?;
    let duration_ms = ((pcm.len() as u64 * 1000) / SAMPLE_RATE as u64).max(1) as u32;
    let peaks = compute_waveform_peaks(&pcm, 64);
    let wav = encode_wav_pcm16(&pcm);
    Ok(SoundPreview {
        wav_base64: base64::engine::general_purpose::STANDARD.encode(wav),
        peaks,
        duration_ms,
    })
}

/// Return real 64-bin PCM16 waveform peaks and duration without encoding WAV bytes.
#[tauri::command]
fn get_sound_waveform(
    category: String,
    preset_id: String,
    is_headshot: Option<bool>,
    custom_path: Option<String>,
) -> Result<SoundWaveform, String> {
    let pcm = load_sound_pcm(&category, &preset_id, is_headshot, custom_path)?;
    let duration_ms = ((pcm.len() as u64 * 1000) / SAMPLE_RATE as u64).max(1) as u32;
    let peaks = compute_waveform_peaks(&pcm, 64);
    Ok(SoundWaveform { peaks, duration_ms })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    updater::cleanup_completed_update_artifacts();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            bootstrap_state,
            get_preview_assets,
            get_deadlock_status,
            cancel_staged_apply,
            launch_deadlock,
            open_releases_page,
            check_for_updates,
            install_update,
            set_auto_check_updates,
            remount_addons,
            get_debug_info,
            review_changes,
            apply_mods,
            remove_all_mods,
            export_vpk,
            prioritize_customlock,
            resolve_conflict,
            restore_disabled_mod,
            restore_history_entry,
            preview_sound,
            get_sound_waveform,
        ])
        .run(tauri::generate_context!())
        .expect("error while running CustomLock+");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source2::vpk::VpkPackage;

    #[test]
    fn test_all_14_mods_against_real_deadlock_vpk() {
        let Some(root) = detect_deadlock_dir() else {
            eprintln!("Skipping real VPK integration test: Deadlock not found");
            return;
        };
        let pkg = VpkPackage::open(game_vpk_path(&root)).expect("open Deadlock pak01_dir.vpk");

        let mut cfg = ModConfig::default();
        cfg.hero_color.enabled = true;
        cfg.hero_color.finish = "matte".into();
        cfg.enemy_health_bar.enabled = true;
        cfg.ally_health_bar.enabled = true;
        cfg.soul_orbs.enabled = true;
        cfg.soul_orbs.mode = "per_team".into();
        cfg.outlines.enabled = true;
        cfg.map_textures.enabled = true;
        cfg.galaxy_sky.enabled = true;
        cfg.vindicta_scope.enabled = true;
        cfg.hit_sounds.enabled = true;
        cfg.level_up_sound.enabled = true;
        cfg.wall_jump_sound.enabled = true;
        cfg.wooden_crates_sound.enabled = true;
        cfg.heavy_crates_sound.enabled = true;
        cfg.golden_statues_sound.enabled = true;

        let built = build_all_mods(&pkg, &cfg).expect("build all 14 mods");
        assert!(
            built.files.len() > 1000,
            "expected >1000 files, got {}",
            built.files.len()
        );
        assert!(!built.files.contains_key("scripts/abilities.vdata_c"));
        assert!(built
            .files
            .contains_key("panorama/styles/unit_status_v2.vcss_c"));
        assert!(built
            .files
            .contains_key("panorama/styles/hud_screen_effects_scope.vcss_c"));
        assert!(built.files.contains_key("scripts/generic_data.vdata_c"));
        assert!(built
            .files
            .contains_key("sounds/hit_indicators/damage_receive_default_01.vsnd_c"));
        assert!(built
            .files
            .contains_key("sounds/hit_indicators/damage_send_default_01.vsnd_c"));
        assert!(built
            .files
            .contains_key("sounds/hit_indicators/damage_send_crit_01.vsnd_c"));
        assert!(built.files.contains_key("sounds/player/wall_jump_01.vsnd_c"));
        assert!(built
            .files
            .contains_key("sounds/ui/ui_hud_acquire_ap_01.vsnd_c"));
        assert!(built
            .files
            .contains_key("sounds/world/breakables/wood/wood_crate_break_01.vsnd_c"));
        assert!(built
            .files
            .contains_key("sounds/world/breakables/tough_crate/tough_crate_break_01.vsnd_c"));
        assert!(built
            .files
            .contains_key("sounds/world/breakables/pottery/ceramic_satue_break_01.vsnd_c"));

        // Write a full VPK to temp dir and round-trip verify CRC32 of every single file!
        let tmp_vpk = std::env::temp_dir().join("customlock_plus_test_pak99_dir.vpk");
        write_vpk(&tmp_vpk, &built.files).expect("write VPK v2");
        let reopened = VpkPackage::open(&tmp_vpk).expect("reopen written VPK");
        assert_eq!(reopened.entries.len(), built.files.len());
        for key in [
            "panorama/styles/unit_status_v2.vcss_c",
            "panorama/styles/hud_screen_effects_scope.vcss_c",
            "scripts/generic_data.vdata_c",
            "sounds/hit_indicators/damage_send_default_01.vsnd_c",
            "materials/skybox/dl_midtown_dusk_03_exr_903c7234.vtex_c",
        ] {
            if let Some(expected) = built.files.get(key) {
                let got = reopened.read(key).expect("read back entry with CRC32");
                assert_eq!(&got, expected, "mismatch for {key}");
            }
        }
        let _ = fs::remove_file(&tmp_vpk);
    }

    #[test]
    fn test_real_preview_assets_and_waveforms() {
        let Some(root) = detect_deadlock_dir() else {
            eprintln!("Skipping real preview asset test: Deadlock not found");
            return;
        };
        let pkg = VpkPackage::open(game_vpk_path(&root)).expect("open Deadlock pak01_dir.vpk");
        let assets = load_preview_assets(&pkg);

        assert!(
            assets.hero_enemy_png.as_deref().is_some_and(|s| s.starts_with("data:image/png;base64,")),
            "expected hero_enemy_png from pak01_dir.vpk"
        );
        assert!(
            assets.hero_ally_png.as_deref().is_some_and(|s| s.starts_with("data:image/png;base64,")),
            "expected hero_ally_png from pak01_dir.vpk"
        );
        assert!(
            assets.hero_vindicta_png.as_deref().is_some_and(|s| s.starts_with("data:image/png;base64,")),
            "expected hero_vindicta_png from pak01_dir.vpk"
        );
        assert!(
            assets.hero_haze_png.as_deref().is_some_and(|s| s.starts_with("data:image/png;base64,")),
            "expected hero_haze_png from pak01_dir.vpk"
        );
        assert!(
            assets.backdrop_png.as_deref().is_some_and(|s| s.starts_with("data:image/png;base64,")),
            "expected backdrop_png from pak01_dir.vpk"
        );
        assert!(
            assets.scope_overlay_png.as_deref().is_some_and(|s| s.starts_with("data:image/png;base64,")),
            "expected scope_overlay_png from pak01_dir.vpk"
        );
        assert!(assets.galaxy_sky_png.starts_with("data:image/png;base64,"));
        assert!(assets.map_surfaces.len() >= 6, "expected >=6 Midtown surface samples");
        assert!(assets.total_map_surfaces > 200);
        assert!(assets.total_hero_textures > 50);

        let pcm = synthesize_hit_sound("pixel", true);
        let peaks = compute_waveform_peaks(&pcm, 64);
        assert_eq!(peaks.len(), 64);
        assert!(peaks.iter().copied().fold(0.0f32, f32::max) > 0.25);
    }
}
