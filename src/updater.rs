use crate::crypto::sha256_hex;
use crate::http::{http_get, http_request};
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_REPO: &str = "aozora-kenzu/KryonWeb";
pub const DONATE_URL: &str = "https://sociabuzz.com/akz_team/tribe";
pub const WEBSITE_URL: &str = "https://botsec.dev";
pub const TELEGRAM_URL: &str = "https://t.me/AozoraKZ";
pub const GITHUB_PROFILE_URL: &str = "https://github.com/aozora-kenzu";
pub const GITHUB_REPO_URL: &str = "https://github.com/aozora-kenzu/KryonWeb";
pub const DEV_EMAIL: &str = "aozora@botsec.dev";
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone)]
pub struct ReleaseInfo {
    pub version: String,
    #[allow(dead_code)]
    pub tag: String,
    #[allow(dead_code)]
    pub html_url: String,
    pub exe_download_url: Option<String>,
    pub sha256_url: Option<String>,
}

pub fn check_latest_release() -> Result<Option<ReleaseInfo>, String> {
    let url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    let ua = format!("KryonWeb/{APP_VERSION}");
    let (status, bytes) = http_request(
        "GET",
        &url,
        &[("Accept", "application/vnd.github+json"), ("User-Agent", &ua)],
        None,
    )?;
    if status == 404 {
        return Ok(None);
    }
    if status >= 400 {
        return Err(format!("GitHub API returned HTTP {status}"));
    }
    let val: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let tag = val.get("tag_name").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    if version.is_empty() || !is_newer_version(APP_VERSION, &version) {
        return Ok(None);
    }
    let html_url = val
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or(GITHUB_REPO_URL)
        .to_string();

    let mut exe_download_url = None;
    let mut sha256_url = None;
    if let Some(assets) = val.get("assets").and_then(|a| a.as_array()) {
        for a in assets {
            let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let dl = a.get("browser_download_url").and_then(|v| v.as_str()).unwrap_or("");
            if name.eq_ignore_ascii_case("KryonWeb.exe") {
                exe_download_url = Some(dl.to_string());
            } else if name.eq_ignore_ascii_case("KryonWeb.exe.sha256") {
                sha256_url = Some(dl.to_string());
            }
        }
    }

    Ok(Some(ReleaseInfo {
        version,
        tag,
        html_url,
        exe_download_url,
        sha256_url,
    }))
}

pub fn verify_sha256_checksum(exe_bytes: &[u8], checksum_text: &str) -> Result<(), String> {
    let expected = parse_sha256_line(checksum_text)
        .ok_or_else(|| "Invalid or missing SHA-256 checksum. Update cancelled.".to_string())?;
    let actual = sha256_hex(exe_bytes);
    if !actual.eq_ignore_ascii_case(&expected) {
        return Err("SHA-256 verification failed. Update cancelled.".to_string());
    }
    Ok(())
}

pub fn download_and_stage_update(info: &ReleaseInfo, updates_dir: &Path) -> Result<PathBuf, String> {
    let exe_url = info
        .exe_download_url
        .as_deref()
        .ok_or_else(|| "Release does not include KryonWeb.exe asset.".to_string())?;
    let hash_url = info
        .sha256_url
        .as_deref()
        .ok_or_else(|| "Release does not include KryonWeb.exe.sha256 checksum asset. Update cancelled.".to_string())?;

    let hash_bytes = http_get(hash_url)
        .map_err(|e| format!("Failed to download SHA-256 checksum: {e}"))?;
    let hash_text = String::from_utf8_lossy(&hash_bytes);
    if parse_sha256_line(&hash_text).is_none() {
        return Err("Invalid SHA-256 checksum file format. Update cancelled.".to_string());
    }

    fs::create_dir_all(updates_dir).map_err(|e| e.to_string())?;
    let exe_bytes = http_get(exe_url)?;
    if exe_bytes.len() < 100_000 {
        return Err("Downloaded executable is unexpectedly small.".to_string());
    }

    verify_sha256_checksum(&exe_bytes, &hash_text)?;

    let staged = updates_dir.join(format!("KryonWeb-{}.exe", info.version));
    crate::config::atomic_write(&staged, &exe_bytes).map_err(|e| e.to_string())?;
    Ok(staged)
}

/// Jalankan helper PowerShell eksternal untuk menimpa `.exe` secara aman tanpa menyentuh `data/`.
/// Script helper ditempatkan di folder privat `staged_exe` dengan nama unik per-PID & timestamp,
/// menghapus dirinya sendiri setelah selesai, dan memperbarui `DisplayVersion` registry bila mode installed.
pub fn launch_self_replace_and_restart(
    staged_exe: &Path,
    target_exe: &Path,
    current_pid: u32,
    new_version: Option<&str>,
) -> Result<(), String> {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let script_dir = staged_exe
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    fs::create_dir_all(&script_dir).map_err(|e| e.to_string())?;
    let script_path = script_dir.join(format!("kryonweb-update-{current_pid}-{ts}.ps1"));
    let script_s = script_path.to_string_lossy().replace('\'', "''");
    let staged_s = staged_exe.to_string_lossy().replace('\'', "''");
    let target_s = target_exe.to_string_lossy().replace('\'', "''");
    let backup_s = format!("{target_s}.bak");
    let is_installed = target_exe
        .parent()
        .is_some_and(|d| d.join("installed.flag").exists());
    let reg_update_block = match (is_installed, new_version) {
        (true, Some(ver)) if !ver.trim().is_empty() => {
            let ver_s = ver.trim().replace('\'', "''");
            format!(
                "             $regPath = 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\KryonWeb'\r\n\
                 if (Test-Path $regPath) {{ Set-ItemProperty -Path $regPath -Name 'DisplayVersion' -Value '{ver_s}' -ErrorAction SilentlyContinue }}\r\n"
            )
        }
        _ => String::new(),
    };

    let script = format!(
        "$ErrorActionPreference = 'Stop'\r\n\
         $pidToWait = {current_pid}\r\n\
         for ($i = 0; $i -lt 60; $i++) {{\r\n\
             if (-not (Get-Process -Id $pidToWait -ErrorAction SilentlyContinue)) {{ break }}\r\n\
             Start-Sleep -Milliseconds 250\r\n\
         }}\r\n\
         $staged = '{staged_s}'\r\n\
         $target = '{target_s}'\r\n\
         $backup = '{backup_s}'\r\n\
         $selfScript = '{script_s}'\r\n\
         try {{\r\n\
             if (Test-Path -LiteralPath $backup) {{ Remove-Item -LiteralPath $backup -Force }}\r\n\
             if (Test-Path -LiteralPath $target) {{ Move-Item -LiteralPath $target -Destination $backup -Force }}\r\n\
             Move-Item -LiteralPath $staged -Destination $target -Force\r\n\
             if (Test-Path -LiteralPath $backup) {{ Remove-Item -LiteralPath $backup -Force }}\r\n\
{reg_update_block}\
             Start-Process -FilePath $target\r\n\
         }} catch {{\r\n\
             if ((Test-Path -LiteralPath $backup) -and (-not (Test-Path -LiteralPath $target))) {{\r\n\
                 Move-Item -LiteralPath $backup -Destination $target -Force\r\n\
             }}\r\n\
         }} finally {{\r\n\
             Remove-Item -LiteralPath $selfScript -Force -ErrorAction SilentlyContinue\r\n\
         }}\r\n"
    );
    crate::config::atomic_write(&script_path, script.as_bytes()).map_err(|e| e.to_string())?;

    Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File"])
        .arg(&script_path)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Failed to start updater helper: {e}"))?;
    Ok(())
}

pub fn parse_sha256_line(content: &str) -> Option<String> {
    let first = content.lines().find(|l| !l.trim().is_empty())?;
    let token = first.split_whitespace().next()?;
    if token.len() == 64 && token.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(token.to_ascii_lowercase())
    } else {
        None
    }
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    let parse = |s: &str| -> (u32, u32, u32) {
        let mut parts = s.trim_start_matches(['v', 'V']).split('.');
        let a = parts.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        let b = parts.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        let c = parts.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        (a, b, c)
    };
    parse(candidate) > parse(current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_versions() {
        assert!(is_newer_version("1.0.0", "1.0.1"));
        assert!(is_newer_version("1.0.0", "v1.2.0"));
        assert!(!is_newer_version("1.2.0", "1.2.0"));
        assert!(!is_newer_version("2.0.0", "1.9.9"));
    }

    #[test]
    fn parses_sha256_file_line() {
        let h = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(parse_sha256_line(&format!("{h}  KryonWeb.exe\n")), Some(h.to_string()));
        assert_eq!(parse_sha256_line("not-a-hash KryonWeb.exe"), None);
    }

    #[test]
    fn verify_checksum_enforces_valid_matching_sha256() {
        let payload = b"abc";
        let valid_hash = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(verify_sha256_checksum(payload, &format!("{valid_hash}  KryonWeb.exe\n")).is_ok());
        assert!(verify_sha256_checksum(payload, "").is_err());
        assert!(verify_sha256_checksum(payload, "not-a-valid-sha256").is_err());
        let wrong_hash = "0000000000000000000000000000000000000000000000000000000000000000";
        assert!(verify_sha256_checksum(payload, wrong_hash).is_err());
    }

    #[test]
    fn download_and_stage_rejects_missing_sha256_asset() {
        let info = ReleaseInfo {
            version: "1.0.1".to_string(),
            tag: "v1.0.1".to_string(),
            html_url: GITHUB_REPO_URL.to_string(),
            exe_download_url: Some("https://example.invalid/KryonWeb.exe".to_string()),
            sha256_url: None,
        };
        let err = download_and_stage_update(&info, &std::env::temp_dir()).unwrap_err();
        assert!(err.contains("sha256"));
    }
}
