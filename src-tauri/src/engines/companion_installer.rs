//! Optional 1-click downloader for official upstream `deckcraft-cli` and `wordcraft-cli`
//! binaries directly from `storytold/deckcraft` and `storytold/wordcraft` GitHub Releases.
//!
//! Security & cross-platform invariants:
//! - Strictly opt-in (triggered by the user in First-Run Setup or Settings).
//! - Blocked over School LAN (`BLOCKED_LAN_COMMANDS`) so remote clients cannot download binaries.
//! - Zero `sudo` / admin rights: installs to `~/.local/bin/` (macOS/Linux) or
//!   `%LOCALAPPDATA%\MCraft\bin\` (Windows).
//! - Extracts ONLY the target CLI executable (`deckcraft-cli` / `wordcraft-cli`), checks
//!   executable magic bytes (Mach-O / PE `MZ` / ELF), atomically renames, sets `0755` on Unix,
//!   clears `com.apple.quarantine` on macOS, and verifies `--version`.

use crate::error::AppError;
use serde::{Deserialize, Serialize};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CompanionEngineId {
    Deckcraft,
    Wordcraft,
}

impl CompanionEngineId {
    pub fn repo(self) -> &'static str {
        match self {
            Self::Deckcraft => "storytold/deckcraft",
            Self::Wordcraft => "storytold/wordcraft",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Deckcraft => "DeckCraft CLI",
            Self::Wordcraft => "WordCraft CLI",
        }
    }

    pub fn binary_stem(self) -> &'static str {
        match self {
            Self::Deckcraft => "deckcraft-cli",
            Self::Wordcraft => "wordcraft-cli",
        }
    }

    pub fn binary_filename(self) -> &'static str {
        match (self, cfg!(target_os = "windows")) {
            (Self::Deckcraft, true) => "deckcraft-cli.exe",
            (Self::Deckcraft, false) => "deckcraft-cli",
            (Self::Wordcraft, true) => "wordcraft-cli.exe",
            (Self::Wordcraft, false) => "wordcraft-cli",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompanionEngineStatus {
    pub id: String,
    pub name: String,
    pub repo: String,
    pub installed: bool,
    pub path: Option<String>,
    pub install_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompanionEnginesStatus {
    pub deckcraft: CompanionEngineStatus,
    pub wordcraft: CompanionEngineStatus,
}

/// User-writable directory where MCraft installs optional downloaded CLI binaries.
pub fn companion_bin_dir() -> Option<PathBuf> {
    if cfg!(target_os = "windows") {
        std::env::var_os("LOCALAPPDATA")
            .map(|p| PathBuf::from(p).join("MCraft").join("bin"))
            .or_else(|| {
                std::env::var_os("USERPROFILE")
                    .map(|p| PathBuf::from(p).join(".local").join("bin"))
            })
    } else {
        std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local").join("bin"))
    }
}

pub fn find_in_companion_bin_dir(stem: &str) -> Option<PathBuf> {
    let dir = companion_bin_dir()?;
    let filename = if cfg!(target_os = "windows") {
        format!("{stem}.exe")
    } else {
        stem.to_string()
    };
    let p = dir.join(filename);
    if p.is_file() {
        Some(p)
    } else {
        None
    }
}

pub fn get_companion_engines_status() -> CompanionEnginesStatus {
    let dir_str = companion_bin_dir()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let dc_path = crate::engines::slideshow_engine::resolve_deckcraft_cli();
    let wc_path = crate::engines::wordcraft_engine::resolve_wordcraft_cli();
    CompanionEnginesStatus {
        deckcraft: CompanionEngineStatus {
            id: "deckcraft".into(),
            name: "DeckCraft CLI".into(),
            repo: CompanionEngineId::Deckcraft.repo().into(),
            installed: dc_path.is_some(),
            path: dc_path.map(|p| p.to_string_lossy().to_string()),
            install_dir: dir_str.clone(),
        },
        wordcraft: CompanionEngineStatus {
            id: "wordcraft".into(),
            name: "WordCraft CLI".into(),
            repo: CompanionEngineId::Wordcraft.repo().into(),
            installed: wc_path.is_some(),
            path: wc_path.map(|p| p.to_string_lossy().to_string()),
            install_dir: dir_str,
        },
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchedAsset {
    pub name: String,
    pub download_url: String,
    pub is_tar_gz: bool,
    pub is_zip: bool,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    assets: Vec<GithubAsset>,
}

/// Selects the right upstream release archive for `(engine, os, arch)`.
pub fn pick_release_asset(
    engine: CompanionEngineId,
    os: &str,
    arch: &str,
    assets: &[(String, String)],
) -> Option<MatchedAsset> {
    let stem = match engine {
        CompanionEngineId::Deckcraft => "deckcraft",
        CompanionEngineId::Wordcraft => "wordcraft",
    };

    let (need_substrings, is_tar_gz, is_zip): (Vec<String>, bool, bool) = match (os, arch) {
        ("macos", "aarch64") => (vec![format!("{stem}-cli-"), "macos-aarch64.zip".into()], false, true),
        ("macos", "x86_64") => (vec![format!("{stem}-cli-"), "macos-x86_64.zip".into()], false, true),
        ("windows", "x86_64") => (vec![format!("{stem}-"), "windows-x64-portable.zip".into()], false, true),
        ("windows", "aarch64") => (vec![format!("{stem}-"), "windows-arm64-portable.zip".into()], false, true),
        ("linux", "x86_64") => (vec![format!("{stem}-"), "linux-x86_64.tar.gz".into()], true, false),
        ("linux", "aarch64") => (vec![format!("{stem}-"), "linux-aarch64.tar.gz".into()], true, false),
        _ => return None,
    };

    for (name, url) in assets {
        if name.ends_with(".asc") || name.ends_with(".sig") {
            continue;
        }
        if need_substrings.iter().all(|sub| name.contains(sub.as_str())) {
            return Some(MatchedAsset {
                name: name.clone(),
                download_url: url.clone(),
                is_tar_gz,
                is_zip,
            });
        }
    }
    None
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

fn extract_from_zip(archive_bytes: &[u8], target_filename: &str) -> Result<Vec<u8>, AppError> {
    let mut zip = zip::ZipArchive::new(Cursor::new(archive_bytes))
        .map_err(|e| AppError::ExternalTool(format!("Failed to open zip archive: {e}")))?;
    for i in 0..zip.len() {
        let mut file = zip
            .by_index(i)
            .map_err(|e| AppError::ExternalTool(format!("Zip entry read error: {e}")))?;
        if file.is_dir() {
            continue;
        }
        let name = Path::new(file.name())
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        if name.eq_ignore_ascii_case(target_filename) {
            let mut out = Vec::new();
            file.read_to_end(&mut out)
                .map_err(|e| AppError::ExternalTool(format!("Zip extract error: {e}")))?;
            return Ok(out);
        }
    }
    Err(AppError::ExternalTool(format!(
        "Could not find '{target_filename}' inside downloaded zip archive."
    )))
}

fn extract_from_tar_gz(archive_bytes: &[u8], target_filename: &str) -> Result<Vec<u8>, AppError> {
    if archive_bytes.len() < 2 || archive_bytes[0] != 0x1f || archive_bytes[1] != 0x8b {
        return Err(AppError::ExternalTool(
            "Downloaded archive is not a valid gzip tarball.".into(),
        ));
    }
    let decoder = flate2::read::GzDecoder::new(Cursor::new(archive_bytes));
    let mut archive = tar::Archive::new(decoder);
    let entries = archive
        .entries()
        .map_err(|e| AppError::ExternalTool(format!("Failed to read tar.gz archive: {e}")))?;
    for entry_res in entries {
        let mut entry = entry_res
            .map_err(|e| AppError::ExternalTool(format!("Corrupt tar.gz entry: {e}")))?;
        let path = entry
            .path()
            .map_err(|e| AppError::ExternalTool(format!("Invalid archive entry path: {e}")))?;
        let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
        if name == target_filename && entry.header().entry_type().is_file() {
            let mut out = Vec::new();
            entry
                .read_to_end(&mut out)
                .map_err(|e| AppError::ExternalTool(format!("Tar extract error: {e}")))?;
            return Ok(out);
        }
    }
    Err(AppError::ExternalTool(format!(
        "Could not find '{target_filename}' inside downloaded tar.gz archive."
    )))
}

fn atomic_install_binary(bytes: &[u8], dest: &Path) -> Result<(), AppError> {
    let parent = dest
        .parent()
        .ok_or_else(|| AppError::ExternalTool("Invalid install destination path.".into()))?;
    std::fs::create_dir_all(parent)?;
    let tmp = parent.join(format!(".{}.tmp.{}", dest.file_name().and_then(|s| s.to_str()).unwrap_or("cli"), uuid::Uuid::new_v4().simple()));
    std::fs::write(&tmp, bytes)?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))?;
    }

    #[cfg(windows)]
    {
        if dest.exists() {
            let _ = std::fs::remove_file(dest);
        }
    }

    if let Err(e) = std::fs::rename(&tmp, dest) {
        let _ = std::fs::remove_file(&tmp);
        return Err(AppError::ExternalTool(format!(
            "Failed to finalize binary at {}: {e}",
            dest.display()
        )));
    }

    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("xattr")
            .args(["-d", "com.apple.quarantine"])
            .arg(dest)
            .output();
    }

    Ok(())
}

pub async fn install_companion_engine<F>(
    engine: CompanionEngineId,
    mut on_progress: F,
) -> Result<CompanionEnginesStatus, AppError>
where
    F: FnMut(&str, &str, u8),
{
    let os = std::env::consts::OS;
    let arch = std::env::consts::ARCH;
    let bin_dir = companion_bin_dir()
        .ok_or_else(|| AppError::ExternalTool("Could not determine user bin directory.".into()))?;
    let target_filename = engine.binary_filename();
    let dest = bin_dir.join(target_filename);

    on_progress(
        "resolving",
        &format!("Checking latest {} release on GitHub…", engine.display_name()),
        10,
    );

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(300))
        .user_agent("MCraft-Desktop/0.1")
        .build()
        .map_err(|e| AppError::Network(format!("HTTP client error: {e}")))?;

    let api_url = format!("https://api.github.com/repos/{}/releases/latest", engine.repo());
    let release: GithubRelease = client
        .get(&api_url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| AppError::Network(format!("Failed reaching GitHub API: {e}")))?
        .error_for_status()
        .map_err(|e| AppError::Network(format!("GitHub API error for {}: {e}", engine.repo())))?
        .json()
        .await
        .map_err(|e| AppError::Network(format!("Invalid GitHub release JSON: {e}")))?;

    let pairs: Vec<(String, String)> = release
        .assets
        .into_iter()
        .map(|a| (a.name, a.browser_download_url))
        .collect();
    let matched = pick_release_asset(engine, os, arch, &pairs).ok_or_else(|| {
        AppError::NotFound(format!(
            "No prebuilt {} asset found for {os}/{arch} in release {}.",
            engine.display_name(),
            release.tag_name
        ))
    })?;

    on_progress(
        "downloading",
        &format!("Downloading {} ({})…", matched.name, release.tag_name),
        30,
    );

    let resp = client
        .get(&matched.download_url)
        .send()
        .await
        .map_err(|e| AppError::Network(format!("Download failed: {e}")))?;
    if !resp.status().is_success() {
        return Err(AppError::Network(format!(
            "Download returned HTTP {} for {}.",
            resp.status().as_u16(),
            matched.name
        )));
    }
    let archive_bytes = resp
        .bytes()
        .await
        .map_err(|e| AppError::Network(format!("Failed reading download stream: {e}")))?;
    if archive_bytes.len() < 1_000_000 {
        return Err(AppError::ExternalTool(
            "Downloaded archive is unexpectedly small or incomplete.".into(),
        ));
    }

    on_progress(
        "extracting",
        &format!("Extracting {target_filename}…"),
        70,
    );
    let raw_vec = archive_bytes.to_vec();
    let extracted = tokio::task::spawn_blocking(move || {
        if matched.is_zip {
            extract_from_zip(&raw_vec, target_filename)
        } else if matched.is_tar_gz {
            extract_from_tar_gz(&raw_vec, target_filename)
        } else {
            Ok(raw_vec)
        }
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Extract task failed: {e}")))??;

    if !is_valid_binary_magic(&extracted, os) {
        return Err(AppError::ExternalTool(format!(
            "Extracted {target_filename} failed executable format verification."
        )));
    }

    on_progress(
        "installing",
        &format!("Installing to {}…", dest.display()),
        88,
    );
    let dest_clone = dest.clone();
    tokio::task::spawn_blocking(move || atomic_install_binary(&extracted, &dest_clone))
        .await
        .map_err(|e| AppError::ExternalTool(format!("Install task failed: {e}")))??;

    on_progress("verifying", &format!("Verifying {target_filename}…"), 96);
    let check = Command::new(&dest)
        .arg("--version")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
        .map_err(|e| {
            AppError::ExternalTool(format!(
                "Installed {target_filename} but failed to execute it: {e}"
            ))
        })?;
    if !check.status.success() {
        return Err(AppError::ExternalTool(format!(
            "{target_filename} --version exited with status {}",
            check.status
        )));
    }

    on_progress("done", &format!("{} is ready!", engine.display_name()), 100);
    Ok(get_companion_engines_status())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pick_release_asset_all_platforms() {
        let dc_assets = vec![
            ("deckcraft-cli-0.21.0-macos-aarch64.zip".into(), "https://ex/dc-mac-arm.zip".into()),
            ("deckcraft-cli-0.21.0-macos-x86_64.zip".into(), "https://ex/dc-mac-x64.zip".into()),
            ("deckcraft-0.21.0-windows-x64-portable.zip".into(), "https://ex/dc-win-x64.zip".into()),
            ("deckcraft-0.21.0-linux-x86_64.tar.gz".into(), "https://ex/dc-lin-x64.tar.gz".into()),
            ("deckcraft-0.21.0-linux-x86_64.tar.gz.asc".into(), "https://ex/dc-lin-x64.asc".into()),
        ];

        assert_eq!(
            pick_release_asset(CompanionEngineId::Deckcraft, "macos", "aarch64", &dc_assets)
                .unwrap()
                .name,
            "deckcraft-cli-0.21.0-macos-aarch64.zip"
        );
        assert_eq!(
            pick_release_asset(CompanionEngineId::Deckcraft, "windows", "x86_64", &dc_assets)
                .unwrap()
                .name,
            "deckcraft-0.21.0-windows-x64-portable.zip"
        );
        assert_eq!(
            pick_release_asset(CompanionEngineId::Deckcraft, "linux", "x86_64", &dc_assets)
                .unwrap()
                .name,
            "deckcraft-0.21.0-linux-x86_64.tar.gz"
        );
    }

    #[test]
    fn test_extract_from_zip_and_tar_gz() {
        // Zip roundtrip
        let mut zip_buf = Vec::new();
        {
            let mut zw = zip::ZipWriter::new(Cursor::new(&mut zip_buf));
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("nested/deckcraft-cli.exe", opts).unwrap();
            std::io::Write::write_all(&mut zw, b"MZ-test").unwrap();
            zw.finish().unwrap();
        }
        assert_eq!(extract_from_zip(&zip_buf, "deckcraft-cli.exe").unwrap(), b"MZ-test");

        // Tar.gz roundtrip
        let mut tar_buf = Vec::new();
        {
            let mut tb = tar::Builder::new(&mut tar_buf);
            let payload = b"\x7fELF-test";
            let mut header = tar::Header::new_gnu();
            header.set_size(payload.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            tb.append_data(&mut header, "usr/bin/wordcraft-cli", &payload[..]).unwrap();
            tb.finish().unwrap();
        }
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        std::io::Write::write_all(&mut gz, &tar_buf).unwrap();
        let tgz_bytes = gz.finish().unwrap();
        assert_eq!(
            extract_from_tar_gz(&tgz_bytes, "wordcraft-cli").unwrap(),
            b"\x7fELF-test"
        );
    }
}
