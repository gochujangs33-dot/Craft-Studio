//! Per-user file-association registration (Windows `HKCU\Software\Classes` and macOS LaunchServices).
//! Ensures double-clicking Craft extensions works automatically on any PC/Mac
//! without requiring admin rights or hijacking existing system defaults.

use crate::apps::AppEntry;

#[allow(dead_code)]
const SKIP_COMPLETELY: &[&str] = &["exe", "bin", "app", "dmg"];
#[allow(dead_code)]
const OPEN_WITH_ONLY: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "tif", "tiff", "bmp", "gif",
    "mp4", "mov", "mkv", "avi", "webm", "m4v",
    "wav", "mp3", "flac", "ogg", "aif", "aiff",
    "txt", "md", "pdf", "hwp", "hwpx", "stl", "step", "stp", "obj", "xmp",
];

#[allow(dead_code)]
fn extensions_for(app: &AppEntry) -> Vec<String> {
    let mut exts = app.meta.extensions.clone();
    if app.meta.id == "solidcraft" && !exts.iter().any(|x| x.eq_ignore_ascii_case("sc")) {
        exts.push("sc".to_string());
    }
    exts
}

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as imp;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as imp;

#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
mod imp {
    use super::AppEntry;
    pub fn register_all(_entries: &[AppEntry]) -> (usize, usize) { (0, 0) }
    pub fn ensure_registered_for_current_path(_entries: &[AppEntry]) -> bool { false }
    pub fn unregister_all(_entries: &[AppEntry]) -> usize { 0 }
}

pub use imp::{ensure_registered_for_current_path, register_all, unregister_all};
