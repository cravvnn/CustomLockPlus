//! Pure-Rust GitHub Releases auto-updater with strict SHA-256 verification,
//! structured Before/After release highlight parsing, and safe rollback updates
//! for both NSIS-installed and Portable Windows builds.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const REPO_API_LATEST: &str = "https://api.github.com/repos/cravvnn/CustomLockPlus/releases/latest";
const ALLOWED_RELEASE_URL_PREFIX: &str = "https://github.com/cravvnn/CustomLockPlus/releases";
const ALLOWED_DOWNLOAD_PREFIX: &str =
    "https://github.com/cravvnn/CustomLockPlus/releases/download/";
const MAX_HIGHLIGHTS: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InstallKind {
    NsisInstaller,
    Portable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseHighlight {
    pub title: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AvailableUpdate {
    pub version: String,
    pub tag_name: String,
    pub notes_url: String,
    pub asset_name: Option<String>,
    pub download_url: Option<String>,
    pub expected_sha256: Option<String>,
    pub size_bytes: u64,
    pub install_kind: InstallKind,
    pub can_install: bool,
    pub highlights: Vec<ReleaseHighlight>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    /// `"available"` | `"up_to_date"` | `"error"`
    pub status: String,
    pub current_version: String,
    pub install_kind: InstallKind,
    pub update: Option<AvailableUpdate>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgress {
    /// `"downloading"` | `"verifying"` | `"installing"`
    pub phase: String,
    pub percent: u8,
    pub message: String,
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    html_url: String,
    body: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Debug, Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
    size: u64,
    digest: Option<String>,
}

/// Detect whether this process is running from an NSIS install or a standalone portable copy.
pub fn detect_install_kind() -> InstallKind {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.join("uninstall.exe").is_file() {
                return InstallKind::NsisInstaller;
            }
        }
    }
    InstallKind::Portable
}

/// Remove any leftover `.update_bak` / `.update_new` files beside the running executable
/// and prune cached update folders for versions at or below the currently running version.
pub fn cleanup_completed_update_artifacts() {
    if let Ok(exe) = std::env::current_exe() {
        if let (Some(dir), Some(name)) = (
            exe.parent(),
            exe.file_name().and_then(|n| n.to_str()),
        ) {
            let _ = fs::remove_file(dir.join(format!("{name}.update_bak")));
            let _ = fs::remove_file(dir.join(format!("{name}.update_new")));
        }
    }

    let current = env!("CARGO_PKG_VERSION");
    let updates_root = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("CustomLockPlus")
        .join("updates");

    if let Ok(entries) = fs::read_dir(&updates_root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            if let Some(dir_name) = path.file_name().and_then(|n| n.to_str()) {
                if !is_newer_version(dir_name, current) {
                    let _ = fs::remove_dir_all(&path);
                }
            }
        }
    }
}

fn update_cache_dir(version: &str) -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let safe_ver: String = version
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-' || *c == '_')
        .collect();
    base.join("CustomLockPlus")
        .join("updates")
        .join(if safe_ver.is_empty() {
            "latest".to_string()
        } else {
            safe_ver
        })
}

fn http_agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(6))
        .timeout_read(Duration::from_secs(15))
        .user_agent(&format!("CustomLockPlus/{}", env!("CARGO_PKG_VERSION")))
        .build()
}

/// Validate that a release notes URL belongs strictly to CustomLock+'s GitHub releases.
pub fn is_allowed_release_url(url: &str) -> bool {
    url.starts_with(ALLOWED_RELEASE_URL_PREFIX)
        && !url.contains('"')
        && !url.contains('\'')
        && !url.contains('\n')
        && !url.contains('\r')
}

/// Validate that an asset download URL belongs strictly to CustomLock+'s GitHub release downloads.
pub fn is_allowed_download_url(url: &str) -> bool {
    url.starts_with(ALLOWED_DOWNLOAD_PREFIX)
        && !url.contains('"')
        && !url.contains('\'')
        && !url.contains('\n')
        && !url.contains('\r')
}

/// Compare two version strings (e.g. `"v1.0.2"` > `"1.0.1"`). Ignores pre-release suffixes
/// on release tags since pre-releases are filtered out separately.
pub fn is_newer_version(latest: &str, current: &str) -> bool {
    let parse = |raw: &str| -> Vec<u32> {
        let trimmed = raw.trim().trim_start_matches(['v', 'V']);
        let core = trimmed.split('-').next().unwrap_or(trimmed);
        core.split('.')
            .map(|p| p.parse::<u32>().unwrap_or(0))
            .collect()
    };
    let a = parse(latest);
    let b = parse(current);
    let len = a.len().max(b.len());
    for i in 0..len {
        let av = *a.get(i).unwrap_or(&0);
        let bv = *b.get(i).unwrap_or(&0);
        if av != bv {
            return av > bv;
        }
    }
    false
}

/// Check GitHub's public Latest release for metadata only. Never downloads any binary.
pub fn check_for_updates() -> UpdateCheckResult {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let install_kind = detect_install_kind();
    let agent = http_agent();

    let resp = match agent
        .get(REPO_API_LATEST)
        .set("Accept", "application/vnd.github+json")
        .call()
    {
        Ok(r) => r,
        Err(e) => {
            return UpdateCheckResult {
                status: "error".into(),
                current_version: current,
                install_kind,
                update: None,
                message: Some(format!("Could not reach GitHub Releases: {e}")),
            };
        }
    };

    let release: GitHubRelease = match resp.into_json() {
        Ok(r) => r,
        Err(e) => {
            return UpdateCheckResult {
                status: "error".into(),
                current_version: current,
                install_kind,
                update: None,
                message: Some(format!("Could not parse release metadata: {e}")),
            };
        }
    };

    if release.draft || release.prerelease {
        return UpdateCheckResult {
            status: "up_to_date".into(),
            current_version: current,
            install_kind,
            update: None,
            message: None,
        };
    }

    let version = release
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();

    if !is_newer_version(&version, &current) {
        return UpdateCheckResult {
            status: "up_to_date".into(),
            current_version: current,
            install_kind,
            update: None,
            message: None,
        };
    }

    let wanted_suffix = match install_kind {
        InstallKind::NsisInstaller => "_x64-setup.exe",
        InstallKind::Portable => "_x64-portable.zip",
    };
    let asset = release
        .assets
        .iter()
        .find(|a| a.name.to_ascii_lowercase().ends_with(wanted_suffix));

    let mut expected_sha256 = asset
        .and_then(|a| a.digest.as_deref())
        .and_then(parse_github_digest);

    // Fallback: parse SHA256SUMS.txt asset if GitHub did not populate asset.digest
    if expected_sha256.is_none() {
        if let (Some(target_asset), Some(sums_asset)) = (
            asset,
            release
                .assets
                .iter()
                .find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt")),
        ) {
            if is_allowed_download_url(&sums_asset.browser_download_url) {
                if let Ok(r) = agent.get(&sums_asset.browser_download_url).call() {
                    if let Ok(txt) = r.into_string() {
                        expected_sha256 = parse_sha256sums(&txt, &target_asset.name);
                    }
                }
            }
        }
    }

    let notes_url = if is_allowed_release_url(&release.html_url) {
        release.html_url
    } else {
        ALLOWED_RELEASE_URL_PREFIX.to_string()
    };

    let download_url = asset
        .map(|a| a.browser_download_url.clone())
        .filter(|u| is_allowed_download_url(u));
    let can_install = download_url.is_some() && expected_sha256.is_some();

    let highlights = release
        .body
        .as_deref()
        .map(parse_release_highlights)
        .unwrap_or_default();

    UpdateCheckResult {
        status: "available".into(),
        current_version: current,
        install_kind,
        update: Some(AvailableUpdate {
            version,
            tag_name: release.tag_name,
            notes_url,
            asset_name: asset.map(|a| a.name.clone()),
            download_url,
            expected_sha256,
            size_bytes: asset.map(|a| a.size).unwrap_or(0),
            install_kind,
            can_install,
            highlights,
        }),
        message: None,
    }
}

/// Download (or reuse cached verified download), check SHA-256 byte-for-byte,
/// prepare installation, and launch the detached swap/installer worker.
pub fn download_and_launch_update<F>(
    update: &AvailableUpdate,
    mut on_progress: F,
) -> Result<(), String>
where
    F: FnMut(UpdateProgress),
{
    let Some(download_url) = update.download_url.as_deref() else {
        return Err("This release does not include a matching Windows download.".into());
    };
    if !is_allowed_download_url(download_url) {
        return Err("Refused update download from untrusted URL.".into());
    }
    let Some(expected_sha) = update.expected_sha256.as_deref().and_then(normalize_sha256) else {
        return Err("Release is missing a verified SHA-256 digest.".into());
    };
    let asset_name = update
        .asset_name
        .as_deref()
        .filter(|n| !n.is_empty() && !n.contains(['/', '\\', ':', '"', '\'']))
        .ok_or_else(|| "Invalid update asset filename.".to_string())?;

    let cache_dir = update_cache_dir(&update.version);
    fs::create_dir_all(&cache_dir)
        .map_err(|e| format!("Could not create update folder: {e}"))?;
    let artifact_path = cache_dir.join(asset_name);

    // Reuse an already-downloaded artifact if its SHA-256 matches
    let already_verified = artifact_path.is_file()
        && hash_file_sha256(&artifact_path)
            .map(|h| h == expected_sha)
            .unwrap_or(false);

    if !already_verified {
        on_progress(UpdateProgress {
            phase: "downloading".into(),
            percent: 0,
            message: format!("Downloading CustomLock+ {}...", update.version),
        });

        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(10))
            .timeout_read(Duration::from_secs(60))
            .user_agent(&format!("CustomLockPlus/{}", env!("CARGO_PKG_VERSION")))
            .build();

        let resp = agent
            .get(download_url)
            .call()
            .map_err(|e| format!("Download failed: {e}"))?;

        let total_size = resp
            .header("Content-Length")
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|&n| n > 0)
            .unwrap_or(update.size_bytes);

        let part_path = cache_dir.join(format!("{asset_name}.part"));
        let mut reader = resp.into_reader();
        let mut hasher = Sha256::new();
        let mut downloaded: u64 = 0;
        let mut last_pct: u8 = 0;

        let write_result = (|| -> Result<(), String> {
            let mut f = File::create(&part_path)
                .map_err(|e| format!("Could not create download file: {e}"))?;
            let mut buf = [0u8; 65_536];
            loop {
                let n = reader
                    .read(&mut buf)
                    .map_err(|e| format!("Download interrupted: {e}"))?;
                if n == 0 {
                    break;
                }
                f.write_all(&buf[..n])
                    .map_err(|e| format!("Failed writing update file: {e}"))?;
                hasher.update(&buf[..n]);
                downloaded += n as u64;
                if total_size > 0 {
                    let pct = ((downloaded.saturating_mul(100)) / total_size).min(99) as u8;
                    if pct >= last_pct + 4 || pct == 99 {
                        last_pct = pct;
                        on_progress(UpdateProgress {
                            phase: "downloading".into(),
                            percent: pct,
                            message: format!("Downloading CustomLock+ {} ({pct}%)...", update.version),
                        });
                    }
                }
            }
            f.sync_all()
                .map_err(|e| format!("Failed to flush update download: {e}"))?;
            Ok(())
        })();

        if let Err(err) = write_result {
            let _ = fs::remove_file(&part_path);
            return Err(err);
        }

        on_progress(UpdateProgress {
            phase: "verifying".into(),
            percent: 100,
            message: "Verifying SHA-256 digest...".into(),
        });

        let actual_sha = format!("{:x}", hasher.finalize());
        if actual_sha != expected_sha {
            let _ = fs::remove_file(&part_path);
            return Err(
                "Downloaded file failed SHA-256 verification. Your installed CustomLock+ is unchanged."
                    .into(),
            );
        }

        if artifact_path.exists() {
            let _ = fs::remove_file(&artifact_path);
        }
        fs::rename(&part_path, &artifact_path)
            .map_err(|e| format!("Could not finalize verified download: {e}"))?;
    } else {
        on_progress(UpdateProgress {
            phase: "verifying".into(),
            percent: 100,
            message: "Verified cached download...".into(),
        });
    }

    on_progress(UpdateProgress {
        phase: "installing".into(),
        percent: 100,
        message: "Installing update and restarting...".into(),
    });

    match update.install_kind {
        InstallKind::NsisInstaller => launch_nsis_swap(&artifact_path, &cache_dir),
        InstallKind::Portable => launch_portable_swap(&artifact_path, &cache_dir),
    }
}

#[cfg(windows)]
fn escape_ps_single_quoted(path: &Path) -> String {
    path.to_string_lossy().replace('\'', "''")
}

#[cfg(windows)]
fn spawn_hidden_powershell(script_path: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const DETACHED_PROCESS: u32 = 0x0000_0008;

    Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-File",
            &script_path.to_string_lossy(),
        ])
        .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
        .spawn()
        .map_err(|e| format!("Could not start update worker: {e}"))?;
    Ok(())
}

#[cfg(windows)]
fn launch_nsis_swap(setup_exe: &Path, cache_dir: &Path) -> Result<(), String> {
    let current_exe = std::env::current_exe()
        .map_err(|e| format!("Could not determine current executable path: {e}"))?;
    let pid = std::process::id();
    let script_path = cache_dir.join("apply_nsis_update.ps1");

    let script = format!(
        "$ErrorActionPreference = 'SilentlyContinue'\r\n\
         try {{ Wait-Process -Id {pid} -Timeout 20 }} catch {{}}\r\n\
         Start-Sleep -Milliseconds 350\r\n\
         $p = Start-Process -FilePath '{setup}' -ArgumentList '/S' -Wait -PassThru\r\n\
         Start-Sleep -Milliseconds 400\r\n\
         if (Test-Path -LiteralPath '{exe}') {{ Start-Process -FilePath '{exe}' }}\r\n\
         Remove-Item -LiteralPath '{script}' -Force -ErrorAction SilentlyContinue\r\n",
        pid = pid,
        setup = escape_ps_single_quoted(setup_exe),
        exe = escape_ps_single_quoted(&current_exe),
        script = escape_ps_single_quoted(&script_path),
    );

    fs::write(&script_path, script)
        .map_err(|e| format!("Could not stage NSIS update script: {e}"))?;
    spawn_hidden_powershell(&script_path)
}

#[cfg(windows)]
fn launch_portable_swap(zip_path: &Path, cache_dir: &Path) -> Result<(), String> {
    let current_exe = std::env::current_exe()
        .map_err(|e| format!("Could not determine current executable path: {e}"))?;
    let exe_dir = current_exe
        .parent()
        .ok_or_else(|| "Current executable has no parent directory.".to_string())?;
    let exe_name = current_exe
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "Invalid executable filename.".to_string())?;

    let new_exe = exe_dir.join(format!("{exe_name}.update_new"));
    let bak_exe = exe_dir.join(format!("{exe_name}.update_bak"));

    // Extract customlock-plus.exe from the verified ZIP archive
    let zip_file = File::open(zip_path).map_err(|e| format!("Could not open update zip: {e}"))?;
    let mut archive =
        zip::ZipArchive::new(zip_file).map_err(|e| format!("Update zip is corrupt: {e}"))?;

    let mut extracted = false;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Failed reading update zip entry: {e}"))?;
        let name = entry.name().replace('\\', "/");
        let base = name.rsplit('/').next().unwrap_or(&name);
        if base.eq_ignore_ascii_case("customlock-plus.exe") {
            let mut bytes = Vec::with_capacity(entry.size() as usize);
            entry
                .read_to_end(&mut bytes)
                .map_err(|e| format!("Failed extracting executable from zip: {e}"))?;
            if bytes.len() < 65_536 || &bytes[0..2] != b"MZ" {
                return Err("Extracted update binary failed PE integrity check.".into());
            }
            let mut out = File::create(&new_exe).map_err(|e| {
                format!(
                    "Cannot write to {} (folder may be read-only): {e}",
                    exe_dir.display()
                )
            })?;
            out.write_all(&bytes)
                .map_err(|e| format!("Failed writing staged executable: {e}"))?;
            out.sync_all()
                .map_err(|e| format!("Failed flushing staged executable: {e}"))?;
            extracted = true;
            break;
        }
    }

    if !extracted {
        return Err("Portable update archive did not contain customlock-plus.exe.".into());
    }

    let pid = std::process::id();
    let script_path = cache_dir.join("apply_portable_update.ps1");
    let script = format!(
        "$ErrorActionPreference = 'Stop'\r\n\
         try {{ Wait-Process -Id {pid} -Timeout 20 }} catch {{}}\r\n\
         Start-Sleep -Milliseconds 350\r\n\
         $exe = '{exe}'\r\n\
         $new = '{new_exe}'\r\n\
         $bak = '{bak_exe}'\r\n\
         $swapped = $false\r\n\
         for ($i = 0; $i -lt 12; $i++) {{\r\n\
           try {{\r\n\
             if (Test-Path -LiteralPath $bak) {{ Remove-Item -LiteralPath $bak -Force }}\r\n\
             Move-Item -LiteralPath $exe -Destination $bak -Force\r\n\
             try {{\r\n\
               Move-Item -LiteralPath $new -Destination $exe -Force\r\n\
               $swapped = $true\r\n\
               break\r\n\
             }} catch {{\r\n\
               if (Test-Path -LiteralPath $bak) {{ Move-Item -LiteralPath $bak -Destination $exe -Force }}\r\n\
               throw\r\n\
             }}\r\n\
           }} catch {{\r\n\
             Start-Sleep -Milliseconds 250\r\n\
           }}\r\n\
         }}\r\n\
         if (Test-Path -LiteralPath $exe) {{ Start-Process -FilePath $exe }}\r\n\
         Remove-Item -LiteralPath '{script}' -Force -ErrorAction SilentlyContinue\r\n",
        pid = pid,
        exe = escape_ps_single_quoted(&current_exe),
        new_exe = escape_ps_single_quoted(&new_exe),
        bak_exe = escape_ps_single_quoted(&bak_exe),
        script = escape_ps_single_quoted(&script_path),
    );

    fs::write(&script_path, script)
        .map_err(|e| format!("Could not stage portable update script: {e}"))?;
    spawn_hidden_powershell(&script_path)
}

#[cfg(not(windows))]
fn launch_nsis_swap(_setup_exe: &Path, _cache_dir: &Path) -> Result<(), String> {
    Err("Automatic updates are only supported on Windows.".into())
}

#[cfg(not(windows))]
fn launch_portable_swap(_zip_path: &Path, _cache_dir: &Path) -> Result<(), String> {
    Err("Automatic updates are only supported on Windows.".into())
}

pub fn hash_file_sha256(path: &Path) -> Result<String, String> {
    let mut f = File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65_536];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn normalize_sha256(raw: &str) -> Option<String> {
    let clean = raw
        .trim()
        .strip_prefix("sha256:")
        .unwrap_or(raw.trim())
        .to_ascii_lowercase();
    if clean.len() == 64 && clean.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(clean)
    } else {
        None
    }
}

fn parse_github_digest(digest: &str) -> Option<String> {
    normalize_sha256(digest)
}

/// Extract a 64-hex SHA-256 digest matching `asset_name` from a `SHA256SUMS.txt` file.
pub fn parse_sha256sums(contents: &str, asset_name: &str) -> Option<String> {
    for line in contents.lines() {
        let trimmed = line.trim().trim_start_matches('\u{feff}');
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(hash) = parts.next() else { continue };
        let Some(file) = parts.next() else { continue };
        let clean_file = file.trim_start_matches('*');
        if clean_file.eq_ignore_ascii_case(asset_name) {
            if let Some(norm) = normalize_sha256(hash) {
                return Some(norm);
            }
        }
    }
    None
}

/// Parse short user-facing highlights from a GitHub Release body.
/// Supports Before/After format (`- **Title.** *Before:* ... *After:* ...`) as well as
/// standard bold-titled highlight bullets under `### Highlights` or top-level release notes,
/// stopping before `Downloads`, `SHA-256`, or `Full Changelog` sections.
pub fn parse_release_highlights(body: &str) -> Vec<ReleaseHighlight> {
    let mut out = Vec::new();
    let mut in_skip_section = false;

    for raw_line in body.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('#') {
            let heading = line.trim_start_matches('#').trim().to_ascii_lowercase();
            in_skip_section = heading.contains("download")
                || heading.contains("sha-256")
                || heading.contains("checksum")
                || heading.contains("full changelog");
            continue;
        }
        if in_skip_section {
            continue;
        }
        let Some(bullet) = line
            .strip_prefix("- ")
            .or_else(|| line.strip_prefix("* "))
            .map(str::trim)
        else {
            continue;
        };

        if let Some(hl) = parse_highlight_bullet(bullet) {
            out.push(hl);
            if out.len() >= MAX_HIGHLIGHTS {
                break;
            }
        }
    }

    out
}

fn parse_highlight_bullet(bullet: &str) -> Option<ReleaseHighlight> {
    // Expect bold lead title: **Title.** ... or **Title**: ...
    let rest = bullet.strip_prefix("**")?;
    let end_bold = rest.find("**")?;
    let title = rest[..end_bold]
        .trim()
        .trim_end_matches([':', '.'])
        .trim()
        .to_string();
    if title.is_empty() {
        return None;
    }

    let tail = rest[end_bold + 2..]
        .trim()
        .trim_start_matches([':', '.', '-', '—', '–'])
        .trim();
    if tail.is_empty() {
        return None;
    }

    // Check for Before: / After: markers (plain or italicized/bolded)
    let cleaned = tail
        .replace("*Before:*", "Before:")
        .replace("**Before:**", "Before:")
        .replace("*After:*", "After:")
        .replace("**After:**", "After:");

    if let Some(b_idx) = cleaned.find("Before:") {
        let after_before = &cleaned[b_idx + "Before:".len()..];
        if let Some(a_idx) = after_before.find("After:") {
            let before_text = strip_inline_markdown(&after_before[..a_idx]);
            let after_text = strip_inline_markdown(&after_before[a_idx + "After:".len()..]);
            if !before_text.is_empty() || !after_text.is_empty() {
                return Some(ReleaseHighlight {
                    title,
                    before: if before_text.is_empty() {
                        None
                    } else {
                        Some(before_text)
                    },
                    after: if after_text.is_empty() {
                        None
                    } else {
                        Some(after_text)
                    },
                });
            }
        }
    }

    Some(ReleaseHighlight {
        title,
        before: None,
        after: Some(strip_inline_markdown(tail)),
    })
}

fn strip_inline_markdown(s: &str) -> String {
    s.replace("**", "").replace('`', "").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_semver_comparison() {
        assert!(is_newer_version("v1.0.2", "1.0.1"));
        assert!(is_newer_version("1.1.0", "1.0.9"));
        assert!(is_newer_version("2.0.0", "1.9.9"));
        assert!(!is_newer_version("v1.0.1", "1.0.1"));
        assert!(!is_newer_version("1.0.0", "1.0.1"));
    }

    #[test]
    fn test_parse_before_after_highlights() {
        let body = r#"
### CustomLock+ v1.0.2

**1.0.2**

- **Post-patch remount.** *Before:* Updating Deadlock silently disabled mods until you rebuilt the VPK. *After:* One click re-enables citadel/addons in gameinfo.gi without rebuilding.
- **Read-only gameinfo.gi.** *Before:* Read-only files failed with Access Denied. *After:* CustomLock+ safely updates and preserves your read-only flag.

### Downloads
- **Installer:** CustomLock+_1.0.2_x64-setup.exe

### SHA-256 Checksums
```text
aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  CustomLock+_1.0.2_x64-setup.exe
```
"#;
        let notes = parse_release_highlights(body);
        assert_eq!(notes.len(), 2);
        assert_eq!(notes[0].title, "Post-patch remount");
        assert!(notes[0].before.as_deref().unwrap().contains("silently disabled"));
        assert!(notes[0].after.as_deref().unwrap().contains("One click"));
        assert_eq!(notes[1].title, "Read-only gameinfo.gi");
    }

    #[test]
    fn test_parse_sha256sums_and_url_allowlist() {
        let sums = "\u{feff}9dd0fb2f71fcd6042d58f2dc7ff4b2aeaed0a8764c800a3f4e5ef85f35f4339d  CustomLock+_1.0.1_x64-setup.exe\n\
                    2b76bf3aa3d4b3bcd1d2a141d81e25da9c43918c27d5dca4378d7f36d4d092e1  *CustomLock+_1.0.1_x64-portable.zip\n";
        assert_eq!(
            parse_sha256sums(sums, "CustomLock+_1.0.1_x64-setup.exe").as_deref(),
            Some("9dd0fb2f71fcd6042d58f2dc7ff4b2aeaed0a8764c800a3f4e5ef85f35f4339d")
        );
        assert_eq!(
            parse_sha256sums(sums, "CustomLock+_1.0.1_x64-portable.zip").as_deref(),
            Some("2b76bf3aa3d4b3bcd1d2a141d81e25da9c43918c27d5dca4378d7f36d4d092e1")
        );
        assert!(is_allowed_download_url(
            "https://github.com/cravvnn/CustomLockPlus/releases/download/v1.0.1/CustomLock+_1.0.1_x64-setup.exe"
        ));
        assert!(!is_allowed_download_url("https://evil.example.com/setup.exe"));
        assert!(!is_allowed_release_url("https://evil.example.com/releases"));
    }

    #[test]
    fn test_sha256_file_verification() {
        let tmp = std::env::temp_dir().join("customlock_plus_sha256_test.bin");
        fs::write(&tmp, b"customlock").unwrap();
        let digest = hash_file_sha256(&tmp).unwrap();
        assert_eq!(digest.len(), 64);
        assert_eq!(
            digest,
            format!("{:x}", Sha256::digest(b"customlock"))
        );
        let _ = fs::remove_file(&tmp);
    }
}
