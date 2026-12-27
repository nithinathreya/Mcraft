//! Temporary Internet Access via Cloudflare Quick Tunnel (`cloudflared tunnel --url ...`).
//!
//! Security & DPDP Act 2023 invariants:
//! - Strictly OFF by default and only startable by the Host PC admin (`ManageOrganization`).
//! - Never accepts a remote LAN RPC request (`BLOCKED_LAN_COMMANDS`).
//! - Never passes any API token or vault secret to `cloudflared` (zero-account ephemeral tunnel).
//! - Automatically terminates when the School LAN Server stops or when MCraft exits.
//! - Parses only strict `https://<subdomain>.trycloudflare.com` origins from `cloudflared` output.

use crate::error::AppError;
use crate::security::audit::record_audit_event;
use crate::state::AppState;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};

const CLOUDFLARED_RELEASES_BASE: &str =
    "https://github.com/cloudflare/cloudflared/releases/latest/download";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudflaredReleaseSpec {
    pub asset: &'static str,
    pub url: String,
    pub is_tgz: bool,
    pub bin_name: &'static str,
}

/// Resolves the official GitHub release asset for a given OS and CPU architecture.
pub fn resolve_cloudflared_release_spec(
    os: &str,
    arch: &str,
) -> Result<CloudflaredReleaseSpec, AppError> {
    let (asset, is_tgz, bin_name) = match (os, arch) {
        ("macos", "aarch64") => ("cloudflared-darwin-arm64.tgz", true, "cloudflared"),
        ("macos", "x86_64") => ("cloudflared-darwin-amd64.tgz", true, "cloudflared"),
        ("windows", "x86_64") | ("windows", "aarch64") => {
            ("cloudflared-windows-amd64.exe", false, "cloudflared.exe")
        }
        ("windows", "x86") => ("cloudflared-windows-386.exe", false, "cloudflared.exe"),
        ("linux", "x86_64") => ("cloudflared-linux-amd64", false, "cloudflared"),
        ("linux", "aarch64") => ("cloudflared-linux-arm64", false, "cloudflared"),
        ("linux", "arm") => ("cloudflared-linux-arm", false, "cloudflared"),
        ("linux", "x86") => ("cloudflared-linux-386", false, "cloudflared"),
        _ => {
            return Err(AppError::Validation(format!(
                "Unsupported platform for 1-click cloudflared install: {os}/{arch}. Install manually: {}",
                cloudflared_install_hint()
            )));
        }
    };
    Ok(CloudflaredReleaseSpec {
        asset,
        url: format!("{CLOUDFLARED_RELEASES_BASE}/{asset}"),
        is_tgz,
        bin_name,
    })
}

/// User-writable install destination (no sudo / admin rights required).
pub fn default_cloudflared_install_path() -> Result<PathBuf, AppError> {
    if cfg!(target_os = "windows") {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join(".local")))
            .ok_or_else(|| {
                AppError::ExternalTool("Could not determine LOCALAPPDATA directory on Windows.".into())
            })?;
        return Ok(base.join("cloudflared").join("cloudflared.exe"));
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| AppError::ExternalTool("Could not determine HOME directory.".into()))?;
    Ok(home.join(".local").join("bin").join("cloudflared"))
}

fn is_valid_binary_magic(bytes: &[u8], os: &str) -> bool {
    if bytes.len() < 4 {
        return false;
    }
    match os {
        "windows" => bytes[0] == b'M' && bytes[1] == b'Z',
        "linux" => bytes[0..4] == [0x7f, b'E', b'L', b'F'],
        "macos" => matches!(
            [bytes[0], bytes[1], bytes[2], bytes[3]],
            [0xfe, 0xed, 0xfa, 0xce]
                | [0xfe, 0xed, 0xfa, 0xcf]
                | [0xce, 0xfa, 0xed, 0xfe]
                | [0xcf, 0xfa, 0xed, 0xfe]
                | [0xca, 0xfe, 0xba, 0xbe]
                | [0xbe, 0xba, 0xfe, 0xca]
        ),
        _ => true,
    }
}

fn extract_binary_from_tgz(tgz_bytes: &[u8], target_name: &str) -> Result<Vec<u8>, AppError> {
    if tgz_bytes.len() < 2 || tgz_bytes[0] != 0x1f || tgz_bytes[1] != 0x8b {
        return Err(AppError::ExternalTool(
            "Downloaded cloudflared archive is not a valid gzip tarball.".into(),
        ));
    }
    let decoder = flate2::read::GzDecoder::new(std::io::Cursor::new(tgz_bytes));
    let mut archive = tar::Archive::new(decoder);
    let entries = archive
        .entries()
        .map_err(|e| AppError::ExternalTool(format!("Failed to read cloudflared archive: {e}")))?;

    for entry_res in entries {
        let mut entry = entry_res.map_err(|e| {
            AppError::ExternalTool(format!("Corrupt entry in cloudflared archive: {e}"))
        })?;
        let path = entry
            .path()
            .map_err(|e| AppError::ExternalTool(format!("Invalid archive path: {e}")))?;
        let file_name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
        if file_name == target_name && entry.header().entry_type().is_file() {
            let mut out = Vec::new();
            std::io::Read::read_to_end(&mut entry, &mut out).map_err(|e| {
                AppError::ExternalTool(format!("Failed to extract cloudflared binary: {e}"))
            })?;
            return Ok(out);
        }
    }
    Err(AppError::ExternalTool(format!(
        "Could not locate '{target_name}' inside downloaded archive."
    )))
}

fn atomic_install_binary(bytes: &[u8], dest: &Path) -> Result<(), AppError> {
    let parent = dest
        .parent()
        .ok_or_else(|| AppError::ExternalTool("Invalid cloudflared install path.".into()))?;
    std::fs::create_dir_all(parent)?;
    let tmp_path = parent.join(format!(".cloudflared.tmp.{}", uuid::Uuid::new_v4().simple()));
    std::fs::write(&tmp_path, bytes)?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(&tmp_path, perms)?;
    }

    #[cfg(windows)]
    {
        if dest.exists() {
            let _ = std::fs::remove_file(dest);
        }
    }

    if let Err(e) = std::fs::rename(&tmp_path, dest) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(AppError::ExternalTool(format!(
            "Failed to finalize cloudflared binary at {}: {e}",
            dest.display()
        )));
    }

    #[cfg(target_os = "macos")]
    {
        // Best-effort clear quarantine flag so macOS does not block execution.
        let _ = std::process::Command::new("xattr")
            .args(["-d", "com.apple.quarantine"])
            .arg(dest)
            .output();
    }

    Ok(())
}

/// 1-click user-writable installer for `cloudflared` on macOS, Windows, and Linux.
/// Downloads directly from official `github.com/cloudflare/cloudflared/releases/latest`.
pub async fn install_cloudflared_binary<F>(
    state: &AppState,
    mut on_progress: F,
) -> Result<CloudflareTunnelStatus, AppError>
where
    F: FnMut(&str, &str, u8),
{
    let os = std::env::consts::OS;
    let arch = std::env::consts::ARCH;
    let spec = resolve_cloudflared_release_spec(os, arch)?;
    let dest = default_cloudflared_install_path()?;

    on_progress(
        "downloading",
        &format!("Downloading official {} for {os}/{arch}…", spec.asset),
        20,
    );

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(180))
        .user_agent("MCraft-SchoolLAN/0.1")
        .build()
        .map_err(|e| AppError::Network(format!("HTTP client error: {e}")))?;

    let resp = client
        .get(&spec.url)
        .send()
        .await
        .map_err(|e| AppError::Network(format!("Failed to download cloudflared: {e}")))?;

    if !resp.status().is_success() {
        return Err(AppError::Network(format!(
            "Cloudflare release download returned HTTP {}.",
            resp.status().as_u16()
        )));
    }

    let raw_bytes = resp
        .bytes()
        .await
        .map_err(|e| AppError::Network(format!("Failed reading cloudflared download: {e}")))?;

    if raw_bytes.len() < 1_000_000 {
        return Err(AppError::ExternalTool(
            "Downloaded cloudflared file is unexpectedly small or incomplete.".into(),
        ));
    }

    let binary_bytes = if spec.is_tgz {
        on_progress("extracting", "Extracting cloudflared binary…", 65);
        let raw_vec = raw_bytes.to_vec();
        let target_name = spec.bin_name;
        tokio::task::spawn_blocking(move || extract_binary_from_tgz(&raw_vec, target_name))
            .await
            .map_err(|e| AppError::ExternalTool(format!("Extract task failed: {e}")))??
    } else {
        raw_bytes.to_vec()
    };

    if !is_valid_binary_magic(&binary_bytes, os) {
        return Err(AppError::ExternalTool(
            "Downloaded cloudflared binary failed executable format verification.".into(),
        ));
    }

    on_progress(
        "installing",
        &format!("Installing to {}…", dest.display()),
        82,
    );
    let dest_clone = dest.clone();
    tokio::task::spawn_blocking(move || atomic_install_binary(&binary_bytes, &dest_clone))
        .await
        .map_err(|e| AppError::ExternalTool(format!("Install task failed: {e}")))??;

    on_progress("verifying", "Verifying cloudflared --version…", 94);
    let ver_check = Command::new(&dest)
        .arg("--version")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
        .map_err(|e| {
            AppError::ExternalTool(format!(
                "cloudflared was installed to {} but failed to execute: {e}",
                dest.display()
            ))
        })?;
    if !ver_check.status.success() {
        return Err(AppError::ExternalTool(format!(
            "cloudflared --version exited with status {}",
            ver_check.status
        )));
    }

    let version_str = String::from_utf8_lossy(&ver_check.stdout)
        .trim()
        .to_string();
    let dest_str = dest.to_string_lossy().to_string();
    let _ = state.with_pool(|pool| {
        record_audit_event(
            pool,
            "cf_cloudflared_installed",
            "host_admin",
            &dest_str,
            json!({ "os": os, "arch": arch, "asset": spec.asset, "version": version_str }),
        )
    });

    on_progress("done", "cloudflared is ready!", 100);
    Ok(get_quick_tunnel_status(state))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudflareTunnelStatus {
    pub running: bool,
    pub starting: bool,
    pub public_url: Option<String>,
    pub target_port: u16,
    pub started_at: Option<String>,
    pub cloudflared_available: bool,
    pub cloudflared_path: Option<String>,
    pub install_hint: String,
    pub last_error: Option<String>,
}

impl Default for CloudflareTunnelStatus {
    fn default() -> Self {
        let found = detect_cloudflared_binary();
        Self {
            running: false,
            starting: false,
            public_url: None,
            target_port: 8421,
            started_at: None,
            cloudflared_available: found.is_some(),
            cloudflared_path: found.map(|p| p.to_string_lossy().to_string()),
            install_hint: cloudflared_install_hint().to_string(),
            last_error: None,
        }
    }
}

#[derive(Default)]
pub struct CloudflareTunnelState {
    pub status: CloudflareTunnelStatus,
    pub child: Option<Child>,
    pub manual_stop: bool,
}

impl Drop for CloudflareTunnelState {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.start_kill();
        }
    }
}

pub fn cloudflared_install_hint() -> &'static str {
    if cfg!(target_os = "macos") {
        "brew install cloudflared"
    } else if cfg!(target_os = "windows") {
        "winget install --id Cloudflare.cloudflared"
    } else {
        "Install cloudflared from https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/downloads/"
    }
}

pub fn detect_cloudflared_binary() -> Option<PathBuf> {
    let bin_name = if cfg!(target_os = "windows") {
        "cloudflared.exe"
    } else {
        "cloudflared"
    };

    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let cand = dir.join(bin_name);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }

    let mut extras: Vec<PathBuf> = Vec::new();
    if cfg!(target_os = "macos") {
        extras.push(PathBuf::from("/opt/homebrew/bin/cloudflared"));
        extras.push(PathBuf::from("/usr/local/bin/cloudflared"));
    } else if cfg!(target_os = "windows") {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            extras.push(PathBuf::from(local).join("cloudflared").join("cloudflared.exe"));
        }
        if let Some(pf) = std::env::var_os("ProgramFiles") {
            extras.push(PathBuf::from(pf).join("cloudflared").join("cloudflared.exe"));
        }
    } else {
        extras.push(PathBuf::from("/usr/local/bin/cloudflared"));
        extras.push(PathBuf::from("/usr/bin/cloudflared"));
    }
    if let Some(home) = std::env::var_os("HOME") {
        extras.push(PathBuf::from(home).join(".local").join("bin").join(bin_name));
    }

    extras.into_iter().find(|p| p.is_file())
}

/// Strictly extracts a clean `https://<label>.trycloudflare.com` origin from a log line.
pub fn extract_trycloudflare_url(line: &str) -> Option<String> {
    const PREFIX: &str = "https://";
    const SUFFIX: &str = ".trycloudflare.com";

    let mut search = line;
    while let Some(idx) = search.find(PREFIX) {
        let rest = &search[idx + PREFIX.len()..];
        let host_end = rest
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '.')
            .unwrap_or(rest.len());
        let host = &rest[..host_end];
        if let Some(sub) = host.strip_suffix(SUFFIX) {
            if !sub.is_empty()
                && !sub.contains('.')
                && !sub.starts_with('-')
                && !sub.ends_with('-')
                && sub.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            {
                return Some(format!("{PREFIX}{host}"));
            }
        }
        search = &rest[host_end.min(rest.len())..];
    }
    None
}

pub fn get_quick_tunnel_status(state: &AppState) -> CloudflareTunnelStatus {
    let bin = detect_cloudflared_binary();
    if let Ok(mut guard) = state.cf_tunnel.lock() {
        guard.status.cloudflared_available = bin.is_some();
        guard.status.cloudflared_path = bin.map(|p| p.to_string_lossy().to_string());
        guard.status.install_hint = cloudflared_install_hint().to_string();
        return guard.status.clone();
    }
    CloudflareTunnelStatus::default()
}

pub fn is_tunnel_active(state: &AppState) -> bool {
    state
        .cf_tunnel
        .lock()
        .map(|g| g.status.running || g.status.starting)
        .unwrap_or(false)
}

fn spawn_log_reader<R: tokio::io::AsyncRead + Unpin + Send + 'static>(
    reader: R,
    tunnel_state: Arc<Mutex<CloudflareTunnelState>>,
    port: u16,
) {
    tokio::spawn(async move {
        let mut lines = BufReader::new(reader).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if let Some(url) = extract_trycloudflare_url(&line) {
                if let Ok(mut g) = tunnel_state.lock() {
                    if !g.manual_stop && g.status.target_port == port {
                        g.status.public_url = Some(url);
                        g.status.running = true;
                        g.status.starting = false;
                        g.status.started_at = Some(Utc::now().to_rfc3339());
                        g.status.last_error = None;
                    }
                }
            }
        }
    });
}

pub async fn start_quick_tunnel(
    state: &AppState,
    port: Option<u16>,
) -> Result<CloudflareTunnelStatus, AppError> {
    let (lan_running, lan_port) = {
        let host = state
            .lan_host
            .read()
            .map_err(|_| AppError::Database("LAN state lock poisoned".into()))?;
        (host.status.running, host.status.port)
    };
    if !lan_running {
        return Err(AppError::Validation(
            "Start the School LAN Server first before enabling temporary internet access.".into(),
        ));
    }

    let target_port = port.unwrap_or(lan_port);
    if target_port == 0 {
        return Err(AppError::Validation("Invalid tunnel target port.".into()));
    }

    let Some(bin_path) = detect_cloudflared_binary() else {
        return Err(AppError::NotFound(format!(
            "cloudflared is not installed on this computer. Install it with: {}",
            cloudflared_install_hint()
        )));
    };

    {
        let guard = state
            .cf_tunnel
            .lock()
            .map_err(|_| AppError::Database("Tunnel state lock poisoned".into()))?;
        if (guard.status.running || guard.status.starting)
            && guard.status.target_port == target_port
        {
            return Ok(guard.status.clone());
        }
    }

    // Stop any previous stale child cleanly
    let _ = stop_quick_tunnel(state);

    let local_url = format!("http://127.0.0.1:{target_port}");
    let mut cmd = Command::new(&bin_path);
    cmd.args(["tunnel", "--no-autoupdate", "--url", &local_url])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    #[cfg(target_os = "windows")]
    {
        // Hide console window flash on Windows desktops
        cmd.creation_flags(0x0800_0000);
    }

    let mut child = cmd.spawn().map_err(|e| {
        AppError::ExternalTool(format!("Failed to launch cloudflared: {e}"))
    })?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    {
        let mut guard = state
            .cf_tunnel
            .lock()
            .map_err(|_| AppError::Database("Tunnel state lock poisoned".into()))?;
        guard.manual_stop = false;
        guard.child = Some(child);
        guard.status = CloudflareTunnelStatus {
            running: false,
            starting: true,
            public_url: None,
            target_port,
            started_at: None,
            cloudflared_available: true,
            cloudflared_path: Some(bin_path.to_string_lossy().to_string()),
            install_hint: cloudflared_install_hint().to_string(),
            last_error: None,
        };
    }

    let _ = state.with_pool(|pool| {
        record_audit_event(
            pool,
            "cf_tunnel_started",
            "host_admin",
            &format!("port:{target_port}"),
            json!({ "target": local_url }),
        )
    });

    if let Some(out) = stdout {
        spawn_log_reader(out, state.cf_tunnel.clone(), target_port);
    }
    if let Some(err) = stderr {
        spawn_log_reader(err, state.cf_tunnel.clone(), target_port);
    }

    // Poll briefly so the UI immediately receives the assigned https://*.trycloudflare.com URL
    // (or sees an early exit error) without blocking indefinitely.
    for _ in 0..80 {
        tokio::time::sleep(Duration::from_millis(150)).await;
        let snapshot = {
            let Ok(mut guard) = state.cf_tunnel.lock() else {
                break;
            };
            if let Some(ref mut child) = guard.child {
                if let Ok(Some(exit_status)) = child.try_wait() {
                    guard.child = None;
                    guard.status.running = false;
                    guard.status.starting = false;
                    guard.status.public_url = None;
                    if !guard.manual_stop {
                        guard.status.last_error = Some(format!(
                            "cloudflared exited unexpectedly ({exit_status}). Check internet connectivity and try again."
                        ));
                    }
                    return Ok(guard.status.clone());
                }
            }
            if guard.status.public_url.is_some() || guard.manual_stop {
                return Ok(guard.status.clone());
            }
            guard.status.clone()
        };
        if !snapshot.starting {
            return Ok(snapshot);
        }
    }

    Ok(get_quick_tunnel_status(state))
}

pub fn stop_quick_tunnel(state: &AppState) -> CloudflareTunnelStatus {
    let mut was_active = false;
    let out = if let Ok(mut guard) = state.cf_tunnel.lock() {
        was_active = guard.child.is_some() || guard.status.running || guard.status.starting;
        guard.manual_stop = true;
        if let Some(mut child) = guard.child.take() {
            let _ = child.start_kill();
        }
        guard.status.running = false;
        guard.status.starting = false;
        guard.status.public_url = None;
        guard.status.started_at = None;
        guard.status.last_error = None;
        let bin = detect_cloudflared_binary();
        guard.status.cloudflared_available = bin.is_some();
        guard.status.cloudflared_path = bin.map(|p| p.to_string_lossy().to_string());
        guard.status.clone()
    } else {
        CloudflareTunnelStatus::default()
    };

    if was_active {
        let _ = state.with_pool(|pool| {
            record_audit_event(
                pool,
                "cf_tunnel_stopped",
                "host_admin",
                "quick_tunnel",
                json!({}),
            )
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_trycloudflare_url_valid_and_rejects_spoofed() {
        let log_line = "2026-12-27T12:00:00Z INF |  https://quiet-chalk-board-42.trycloudflare.com  |";
        assert_eq!(
            extract_trycloudflare_url(log_line),
            Some("https://quiet-chalk-board-42.trycloudflare.com".to_string())
        );

        let spoofed = "INF https://evil.com/https://foo.bar.trycloudflare.com";
        assert_eq!(extract_trycloudflare_url(spoofed), None);

        let bad_sub = "INF https://-bad.trycloudflare.com";
        assert_eq!(extract_trycloudflare_url(bad_sub), None);

        let plain = "INF Starting metrics server on 127.0.0.1:4242/metrics";
        assert_eq!(extract_trycloudflare_url(plain), None);
    }

    #[test]
    fn test_install_hint_non_empty() {
        assert!(!cloudflared_install_hint().trim().is_empty());
    }

    #[tokio::test]
    async fn test_tunnel_start_requires_lan_server() {
        let tmp = std::env::temp_dir().join(format!("mcraft_tunnel_test_{}", uuid::Uuid::new_v4()));
        let state = AppState::new(tmp);
        let err = start_quick_tunnel(&state, Some(8421)).await.unwrap_err();
        assert!(err.to_string().contains("School LAN Server"));
    }

    #[test]
    fn test_resolve_cloudflared_release_spec_all_platforms() {
        assert_eq!(
            resolve_cloudflared_release_spec("macos", "aarch64").unwrap().asset,
            "cloudflared-darwin-arm64.tgz"
        );
        assert_eq!(
            resolve_cloudflared_release_spec("macos", "x86_64").unwrap().asset,
            "cloudflared-darwin-amd64.tgz"
        );
        let win = resolve_cloudflared_release_spec("windows", "x86_64").unwrap();
        assert_eq!(win.asset, "cloudflared-windows-amd64.exe");
        assert!(!win.is_tgz);
        let win_arm = resolve_cloudflared_release_spec("windows", "aarch64").unwrap();
        assert_eq!(win_arm.asset, "cloudflared-windows-amd64.exe");
        let lin_x64 = resolve_cloudflared_release_spec("linux", "x86_64").unwrap();
        assert_eq!(lin_x64.asset, "cloudflared-linux-amd64");
        assert!(!lin_x64.is_tgz);
        let lin_arm = resolve_cloudflared_release_spec("linux", "aarch64").unwrap();
        assert_eq!(lin_arm.asset, "cloudflared-linux-arm64");
        assert!(resolve_cloudflared_release_spec("freebsd", "x86_64").is_err());
    }

    #[test]
    fn test_binary_magic_validation() {
        assert!(is_valid_binary_magic(&[b'M', b'Z', 0x90, 0x00], "windows"));
        assert!(!is_valid_binary_magic(b"<!DO", "windows"));
        assert!(is_valid_binary_magic(&[0x7f, b'E', b'L', b'F'], "linux"));
        assert!(!is_valid_binary_magic(b"html", "linux"));
        assert!(is_valid_binary_magic(&[0xcf, 0xfa, 0xed, 0xfe], "macos"));
        assert!(is_valid_binary_magic(&[0xca, 0xfe, 0xba, 0xbe], "macos"));
        assert!(!is_valid_binary_magic(b"404!", "macos"));
    }

    #[test]
    fn test_extract_binary_from_tgz_roundtrip() {
        use flate2::{write::GzEncoder, Compression};
        let mut tar_buf = Vec::new();
        {
            let mut builder = tar::Builder::new(&mut tar_buf);
            let payload = b"fake-macho-binary-bytes";
            let mut header = tar::Header::new_gnu();
            header.set_size(payload.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            builder
                .append_data(&mut header, "cloudflared", &payload[..])
                .unwrap();
            builder.finish().unwrap();
        }
        let mut gz = GzEncoder::new(Vec::new(), Compression::default());
        std::io::Write::write_all(&mut gz, &tar_buf).unwrap();
        let tgz_bytes = gz.finish().unwrap();
        let extracted = extract_binary_from_tgz(&tgz_bytes, "cloudflared").unwrap();
        assert_eq!(extracted, b"fake-macho-binary-bytes");
        assert!(extract_binary_from_tgz(b"not-a-tgz", "cloudflared").is_err());
    }
}
