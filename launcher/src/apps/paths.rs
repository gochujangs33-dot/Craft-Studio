//! Writable app roots and safeguards for project files.

use super::*;

/// Only remove a direct install directory, never a redirected folder or project tree.
pub fn is_removable_app_dir(dir: &Path, id: &str, saves: &Path, custom: &Path) -> bool {
    let (Ok(target), Some(parent)) = (dir.canonicalize(), dir.parent()) else { return false };
    let Ok(base) = parent.canonicalize() else { return false };
    if target.parent() != Some(base.as_path()) || target.file_name() != Some(id.as_ref()) {
        return false;
    }
    [saves, custom].iter().all(|p| {
        p.canonicalize().is_ok_and(|protected| {
            !protected.starts_with(&target) && !target.starts_with(protected)
        })
    })
}

/// Helper to test if a directory is writable
pub fn is_dir_writable(dir: &Path) -> bool {
    let test_dir = if dir.exists() {
        dir.to_path_buf()
    } else {
        dir.parent().unwrap_or(dir).to_path_buf()
    };
    if std::fs::create_dir_all(&test_dir).is_ok() {
        let test_file = test_dir.join(".artcraft_write_test");
        if std::fs::File::create_new(&test_file).is_ok() {
            let _ = std::fs::remove_file(&test_file);
            return true;
        }
    }
    false
}

/// Returns a writable destination directory for downloading/installing an app
pub fn get_writable_app_dir(apps_dir: &Path, meta_id: &str) -> PathBuf {
    let target = apps_dir.join(meta_id);
    if is_dir_writable(&target) || is_dir_writable(apps_dir) {
        return target;
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            let user_dir = PathBuf::from(home)
                .join("Library/Application Support/ArtCraftStudio/apps")
                .join(meta_id);
            let _ = std::fs::create_dir_all(&user_dir);
            return user_dir;
        }
    }
    target
}

/// A portable launcher must never adopt an unrelated apps folder in a parent directory.
pub fn find_apps_dir(exe_dir: &Path) -> PathBuf {
    #[cfg(target_os = "macos")]
    if exe_dir.ends_with("Contents/MacOS") || exe_dir.ends_with("Contents/Resources") {
        return data_dir().join("apps");
    }
    let local = exe_dir.join("apps");
    if !local.exists() && exe_dir.parent().is_some_and(|p| p.ends_with("target")) {
        if let Some(root) = exe_dir.ancestors().nth(3) {
            let dev = root.join("dist/apps");
            if dev.is_dir() { return dev; }
        }
    }
    if is_dir_writable(&local) { local } else { data_dir().join("apps") }
}

/// Base folder where user modified files and projects are saved (`<exe_dir>/SavedFiles`).
pub fn find_saves_dir(exe_dir: &Path) -> PathBuf {
    #[cfg(target_os = "macos")]
    if let Some(home) = std::env::var_os("HOME") {
        if exe_dir.ends_with("Contents/MacOS") || exe_dir.ends_with("Contents/Resources") {
            let saves = PathBuf::from(home).join("Documents/ArtCraftStudio/SavedFiles");
            let _ = std::fs::create_dir_all(&saves);
            return saves;
        }
    }
    let saves = exe_dir.join("SavedFiles");
    if is_dir_writable(&saves) {
        let _ = std::fs::create_dir_all(&saves);
        return saves;
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            let user_saves = PathBuf::from(home).join("Documents/ArtCraftStudio/SavedFiles");
            let _ = std::fs::create_dir_all(&user_saves);
            return user_saves;
        }
    }
    let fallback = data_dir().join("SavedFiles");
    let _ = std::fs::create_dir_all(&fallback);
    fallback
}

/// Folder where user can place custom-modified app binaries (`<exe_dir>/custom_apps/<id>/`).
pub fn find_custom_apps_dir(exe_dir: &Path) -> PathBuf {
    #[cfg(target_os = "macos")]
    if exe_dir.ends_with("Contents/MacOS") || exe_dir.ends_with("Contents/Resources") {
        let custom = data_dir().join("custom_apps");
        let _ = std::fs::create_dir_all(&custom);
        return custom;
    }
    let custom = exe_dir.join("custom_apps");
    if is_dir_writable(&custom) {
        let _ = std::fs::create_dir_all(&custom);
        return custom;
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            let user_custom = PathBuf::from(home).join("Library/Application Support/ArtCraftStudio/custom_apps");
            let _ = std::fs::create_dir_all(&user_custom);
            return user_custom;
        }
    }
    let fallback = data_dir().join("custom_apps");
    let _ = std::fs::create_dir_all(&fallback);
    fallback
}
