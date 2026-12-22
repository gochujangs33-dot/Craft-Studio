//! Shared HTTP client for release checks.

use std::process::Command;
#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Creates a completely silent background process with no console window popping up
pub(super) fn silent_command(program: &str) -> Command {
    #[cfg(windows)]
    { let mut cmd = Command::new(program); cmd.creation_flags(CREATE_NO_WINDOW); cmd }
    #[cfg(not(windows))]
    Command::new(program)
}

/// Fetches response body from a URL using curl, automatically stripping UTF-8 BOM
pub(crate) fn fetch_url_string(url: &str) -> Option<String> {
    let prog = if cfg!(windows) { "curl.exe" } else { "curl" };
    let output = silent_command(prog)
        // TLS certificates are verified (no `-k`): the registry/version data fetched here decides
        // which binaries the updater downloads and runs. curl.exe on Windows uses the system
        // certificate store, so corporate SSL-inspection roots installed there still work.
        .args(["-L", "-s", "--fail", "--max-time", "6", "-A", "ArtCraftStudio", url])
        .output()
        .ok()?;
    if output.status.success() {
        let text = String::from_utf8_lossy(&output.stdout).to_string();
        let cleaned = text.trim_start_matches('\u{feff}').trim().to_string();
        if !cleaned.is_empty() {
            return Some(cleaned);
        }
    }
    None
}
