//! Launcher self-update from the suite's GitHub releases ("my GitHub").
//!
//! A release carries a launcher-only asset next to the full bundles: `ArtCraftStudio.exe` on
//! Windows, `ArtCraftStudio-macos-launcher.zip` (just the `ArtCraftStudio` binary) on macOS.
//! Only the launcher binary is replaced: the Craft apps, SavedFiles and settings stay as they
//! are, and on macOS the rest of the .app bundle (Resources/apps) is kept.
//!
//! Windows and macOS both allow renaming the binary of a running process, so the running
//! launcher moves itself aside to `<name>.old`, copies the new binary into its place and starts
//! it; the `.old` file is removed on the next start.

use crate::updater::{fetch_url_string, is_newer, SUITE_REPO};
use std::path::{Path, PathBuf};
use std::process::Command;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Name of the launcher-only release asset for this platform ("" where there is none).
pub const ASSET_NAME: &str = if cfg!(windows) {
    "ArtCraftStudio.exe"
} else if cfg!(target_os = "macos") {
    "ArtCraftStudio-macos-launcher.zip"
} else {
    ""
};

/// A newer launcher found in the suite's latest release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LauncherRelease {
    pub version: String,
    pub url: String,
    pub size: u64,
    /// Lowercase hex SHA-256 from the release asset's `digest`, when GitHub provides one.
    pub sha256: Option<String>,
}

/// Picks the launcher asset out of a GitHub "latest release" response, if that release is newer
/// than `current`. Only download URLs of the suite repository's own releases are accepted.
pub fn parse_release(json: &str, current: &str, asset_name: &str) -> Option<LauncherRelease> {
    if asset_name.is_empty() {
        return None;
    }
    let rel: serde_json::Value = serde_json::from_str(json).ok()?;
    let version = rel.get("tag_name")?.as_str()?.trim_start_matches('v').to_string();
    if !version.chars().next().is_some_and(|c| c.is_ascii_digit()) || !is_newer(&version, current) {
        return None;
    }
    let asset = rel
        .get("assets")?
        .as_array()?
        .iter()
        .find(|a| a.get("name").and_then(|n| n.as_str()).is_some_and(|n| n.eq_ignore_ascii_case(asset_name)))?;
    let url = asset.get("browser_download_url")?.as_str()?.to_string();
    let expected_prefix = format!("https://github.com/{SUITE_REPO}/releases/download/");
    if !url.starts_with(&expected_prefix) {
        return None;
    }
    let size = asset.get("size")?.as_u64().filter(|s| *s > 0)?;
    let sha256 = asset
        .get("digest")
        .and_then(|d| d.as_str())
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(|h| h.to_ascii_lowercase());
    Some(LauncherRelease { version, url, size, sha256 })
}

/// Asks the suite's latest release whether a newer launcher exists (blocking; run off the UI thread).
pub fn check() -> Option<LauncherRelease> {
    let json = fetch_url_string(&format!("https://api.github.com/repos/{SUITE_REPO}/releases/latest"))?;
    parse_release(&json, CURRENT_VERSION, ASSET_NAME)
}

/// `<launcher>.old`, where the previous binary is parked during an update.
fn old_path(exe: &Path) -> PathBuf {
    let mut name = exe.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(".old");
    exe.with_file_name(name)
}

/// Removes the binary a previous self-update parked aside. Called at startup; a file that is
/// still locked (the old process has not exited yet) is left for the next start.
pub fn cleanup_previous() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(old_path(&exe));
    }
}

/// Downloads the release, verifies it and swaps it in for the running launcher. Returns the
/// path to start (the new binary, or on macOS its .app bundle). Blocking.
pub fn apply(rel: &LauncherRelease) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| format!("현재 실행 파일 경로를 알 수 없습니다: {e}"))?;
    let exe_dir = exe.parent().ok_or("실행 파일 폴더를 알 수 없습니다.")?;
    check_writable(exe_dir)?;

    let work = std::env::temp_dir().join(format!("ArtCraftStudio-self-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| format!("임시 폴더를 만들 수 없습니다: {e}"))?;
    let result = download_and_swap(rel, &exe, &work);
    let _ = std::fs::remove_dir_all(&work);
    result
}

fn download_and_swap(rel: &LauncherRelease, exe: &Path, work: &Path) -> Result<PathBuf, String> {
    let download = work.join(ASSET_NAME);
    let curl = if cfg!(windows) { "curl.exe" } else { "curl" };
    let status = Command::new(curl)
        .args(["-L", "-s", "--fail", "--max-time", "600", "-A", "ArtCraftStudio-Updater", "-o"])
        .arg(&download)
        .arg(&rel.url)
        .status()
        .map_err(|e| format!("다운로드를 시작할 수 없습니다: {e}"))?;
    if !status.success() {
        return Err(format!("런처 v{} 다운로드에 실패했습니다.", rel.version));
    }
    let got = std::fs::metadata(&download).map(|m| m.len()).unwrap_or(0);
    if got != rel.size {
        return Err(format!("다운로드한 파일 크기가 다릅니다 ({got} / {} bytes).", rel.size));
    }
    if let Some(expected) = &rel.sha256 {
        let actual = sha256_of(&download).ok_or("다운로드한 파일의 SHA-256을 계산할 수 없습니다.")?;
        if &actual != expected {
            return Err("다운로드한 파일의 SHA-256이 릴리스와 다릅니다.".to_string());
        }
    }

    let new_binary = if cfg!(target_os = "macos") { unpack_mac_binary(&download, work)? } else { download };
    replace_binary(exe, &new_binary)?;
    after_swap(exe, &rel.version);
    Ok(relaunch_target(exe))
}

fn check_writable(dir: &Path) -> Result<(), String> {
    let probe = dir.join(format!(".artcraft-write-test-{}", std::process::id()));
    match std::fs::write(&probe, b"") {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            Ok(())
        }
        Err(e) => Err(format!(
            "런처 폴더({})에 쓸 수 없어 자동 업데이트를 할 수 없습니다: {e}. 새 버전을 직접 설치해주세요.",
            dir.display()
        )),
    }
}

/// Moves the running binary to `.old` and copies `new_binary` into its place, restoring the old
/// one if the copy fails.
fn replace_binary(exe: &Path, new_binary: &Path) -> Result<(), String> {
    let old = old_path(exe);
    let _ = std::fs::remove_file(&old);
    std::fs::rename(exe, &old).map_err(|e| format!("기존 런처를 옮길 수 없습니다: {e}"))?;
    if let Err(e) = std::fs::copy(new_binary, exe) {
        let _ = std::fs::remove_file(exe);
        let _ = std::fs::rename(&old, exe);
        return Err(format!("새 런처를 설치하지 못해 이전 버전으로 되돌렸습니다: {e}"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(exe, std::fs::Permissions::from_mode(0o755));
    }
    Ok(())
}

/// Finds the `ArtCraftStudio` binary inside the macOS launcher zip.
fn unpack_mac_binary(zip: &Path, work: &Path) -> Result<PathBuf, String> {
    let out = work.join("unpacked");
    let ok = Command::new("ditto").arg("-x").arg("-k").arg(zip).arg(&out).status().is_ok_and(|s| s.success());
    if !ok {
        return Err("런처 압축을 풀 수 없습니다.".to_string());
    }
    find_file(&out, "ArtCraftStudio", 0).ok_or_else(|| "압축 안에 ArtCraftStudio 실행 파일이 없습니다.".to_string())
}

fn find_file(dir: &Path, name: &str, depth: u32) -> Option<PathBuf> {
    if depth > 4 {
        return None;
    }
    let mut subdirs = Vec::new();
    for ent in std::fs::read_dir(dir).ok()?.flatten() {
        let p = ent.path();
        if p.is_dir() {
            subdirs.push(p);
        } else if p.file_name().is_some_and(|n| n == name) {
            return Some(p);
        }
    }
    subdirs.into_iter().find_map(|d| find_file(&d, name, depth + 1))
}

/// macOS: re-sign the swapped binary ad hoc (Apple Silicon refuses unsigned code) and record
/// the new version in the bundle's Info.plist.
#[allow(unused_variables)]
fn after_swap(exe: &Path, version: &str) {
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("xattr").args(["-d", "com.apple.quarantine"]).arg(exe).status();
        let _ = Command::new("codesign").args(["--force", "-s", "-"]).arg(exe).status();
        if let Some(plist) = bundle_of(exe).map(|b| b.join("Contents/Info.plist")) {
            for key in ["CFBundleShortVersionString", "CFBundleVersion"] {
                let _ = Command::new("/usr/libexec/PlistBuddy")
                    .arg("-c")
                    .arg(format!("Set :{key} {version}"))
                    .arg(&plist)
                    .status();
            }
        }
    }
}

/// The `.app` bundle a binary at `X.app/Contents/MacOS/<bin>` belongs to.
#[allow(dead_code)]
fn bundle_of(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let bundle = contents.parent()?;
    (macos.ends_with("MacOS") && contents.ends_with("Contents") && bundle.extension().is_some_and(|e| e == "app"))
        .then(|| bundle.to_path_buf())
}

fn relaunch_target(exe: &Path) -> PathBuf {
    if cfg!(target_os = "macos") {
        if let Some(bundle) = bundle_of(exe) {
            return bundle;
        }
    }
    exe.to_path_buf()
}

/// Starts the updated launcher (a new instance; the caller then exits).
pub fn relaunch(target: &Path) -> std::io::Result<()> {
    if target.extension().is_some_and(|e| e == "app") {
        Command::new("open").arg("-n").arg(target).spawn()?;
    } else {
        Command::new(target).spawn()?;
    }
    Ok(())
}

/// Lowercase hex SHA-256 of a file, using the OS's own tool.
fn sha256_of(path: &Path) -> Option<String> {
    let out = if cfg!(windows) {
        Command::new("certutil").arg("-hashfile").arg(path).arg("SHA256").output().ok()?
    } else {
        Command::new("shasum").args(["-a", "256"]).arg(path).output().ok()?
    };
    if !out.status.success() {
        return None;
    }
    parse_sha256_output(&String::from_utf8_lossy(&out.stdout))
}

/// First 64-hex-digit token in `certutil -hashfile` / `shasum` output (certutil may space the bytes).
fn parse_sha256_output(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let compact: String = line.split_whitespace().take_while(|t| t.bytes().all(|b| b.is_ascii_hexdigit())).collect();
        (compact.len() == 64).then(|| compact.to_ascii_lowercase())
    })
}

#[cfg(test)]
mod tests;
