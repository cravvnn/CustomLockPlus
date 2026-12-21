//! Native Win32 Deadlock process detection, zero-polling exit wait, stage-and-swap on exit,
//! and Steam game launch (`steam://rungameid/1422450`).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::manager::conflicts::{choose_target_vpk_path, find_managed_vpk};
use crate::manager::gameinfo::{ensure_addons_mounted, strip_legacy_outline_convars};
use crate::manager::history::record_snapshot;
use crate::manager::steam::addons_dir;

pub const DEADLOCK_APP_ID: &str = "1422450";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StagedOperation {
    pub action: String, // "apply" | "remove"
    pub target_vpk_name: String,
    pub files_written: usize,
    pub staged_path: String,
    pub summary: String,
}

pub fn staged_meta_path(deadlock_root: &Path) -> PathBuf {
    addons_dir(deadlock_root).join(".customlock_staged.json")
}

pub fn staged_vpk_path(deadlock_root: &Path) -> PathBuf {
    addons_dir(deadlock_root).join(".customlock_staged.vpk")
}

pub fn read_staged(deadlock_root: &Path) -> Option<StagedOperation> {
    let raw = fs::read_to_string(staged_meta_path(deadlock_root)).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn write_staged_meta(deadlock_root: &Path, op: &StagedOperation) -> Result<(), String> {
    let dir = addons_dir(deadlock_root);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(op).map_err(|e| e.to_string())?;
    fs::write(staged_meta_path(deadlock_root), json).map_err(|e| e.to_string())
}

/// Apply any staged VPK operation once `deadlock.exe` is no longer running.
pub fn commit_staged_if_ready(deadlock_root: &Path) -> Result<Option<StagedOperation>, String> {
    if is_deadlock_running() {
        return Ok(None);
    }
    let Some(op) = read_staged(deadlock_root) else {
        return Ok(None);
    };

    if op.action == "remove" {
        let _ = record_snapshot(deadlock_root, "Remove all", &op.summary, Vec::new());
        if let Some((existing, _)) = find_managed_vpk(deadlock_root) {
            let _ = fs::remove_file(existing);
        }
        let _ = strip_legacy_outline_convars(deadlock_root);
    } else {
        let _ = record_snapshot(deadlock_root, "Apply (staged)", &op.summary, Vec::new());
        let _ = ensure_addons_mounted(deadlock_root)?;
        let _ = strip_legacy_outline_convars(deadlock_root);
        let staged_vpk = PathBuf::from(&op.staged_path);
        if staged_vpk.exists() {
            let target = choose_target_vpk_path(deadlock_root);
            if target.exists() {
                let _ = fs::remove_file(&target);
            }
            let mut last_err = None;
            for attempt in 0..4 {
                match fs::rename(&staged_vpk, &target) {
                    Ok(()) => {
                        last_err = None;
                        break;
                    }
                    Err(e) => {
                        last_err = Some(e);
                        std::thread::sleep(std::time::Duration::from_millis(50 * (attempt + 1)));
                    }
                }
            }
            if let Some(e) = last_err {
                return Err(format!("Failed to commit staged VPK: {e}"));
            }
        }
    }

    let _ = fs::remove_file(staged_meta_path(deadlock_root));
    let _ = fs::remove_file(staged_vpk_path(deadlock_root));
    Ok(Some(op))
}

pub fn clear_staged(deadlock_root: &Path) {
    let _ = fs::remove_file(staged_meta_path(deadlock_root));
    let _ = fs::remove_file(staged_vpk_path(deadlock_root));
}

/// Clean up any leftover `*.vpk.tmp` files in `citadel/addons/` from an interrupted write.
pub fn cleanup_stale_tmp_vpks(deadlock_root: &Path) {
    let dir = addons_dir(deadlock_root);
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(|e| e.ok()) {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if name.ends_with(".vpk.tmp") {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Open the official CustomLock+ GitHub Releases page in the default browser.
pub fn open_releases_page_browser() -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        Command::new("cmd")
            .args([
                "/C",
                "start",
                "",
                "https://github.com/cravvnn/CustomLockPlus/releases",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed to open browser: {e}"))?;
        return Ok(());
    }
    #[cfg(not(windows))]
    {
        Err("Opening browser links is only supported on Windows".into())
    }
}

/// Launch Deadlock through Steam (`steam://rungameid/1422450`) without spawning a console window.
pub fn launch_deadlock_via_steam() -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        Command::new("cmd")
            .args(["/C", "start", "", &format!("steam://rungameid/{DEADLOCK_APP_ID}")])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed to open Steam launch URL: {e}"))?;
        return Ok(());
    }
    #[cfg(not(windows))]
    {
        Err("Steam launch is only supported on Windows".into())
    }
}

/// Check if `deadlock.exe` is currently running (native Win32 Toolhelp snapshot, zero shell flash).
pub fn is_deadlock_running() -> bool {
    find_deadlock_pid().is_some()
}

#[cfg(windows)]
pub fn find_deadlock_pid() -> Option<u32> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return None;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut found = None;

        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                if name.eq_ignore_ascii_case("deadlock.exe") {
                    found = Some(entry.th32ProcessID);
                    break;
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
        found
    }
}

#[cfg(not(windows))]
pub fn find_deadlock_pid() -> Option<u32> {
    None
}

/// Block on the OS kernel handle of `deadlock.exe` until it exits (zero polling, zero CPU).
#[cfg(windows)]
pub fn wait_for_pid_exit(pid: u32) {
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, WaitForSingleObject, INFINITE, PROCESS_SYNCHRONIZE,
    };

    unsafe {
        let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if handle.is_null() {
            return;
        }
        let _ = WaitForSingleObject(handle, INFINITE) == WAIT_OBJECT_0;
        CloseHandle(handle);
    }
    // Brief grace window for Windows to release VPK file locks cleanly
    std::thread::sleep(std::time::Duration::from_millis(600));
}

#[cfg(not(windows))]
pub fn wait_for_pid_exit(_pid: u32) {}
