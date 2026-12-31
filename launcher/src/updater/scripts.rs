//! Prepare a private copy of the platform installer for one update job.

use std::path::PathBuf;
use tempfile::TempDir;

#[cfg(any(windows, test))]
pub(super) const UPDATE_SCRIPT_PS1: &str = include_str!("../../../scripts/update-app.ps1");
#[cfg(any(not(windows), test))]
pub(super) const UPDATE_SCRIPT_SH: &str = include_str!("../../../scripts/update-app.sh");

pub(super) struct Installer {
    _dir: TempDir,
    pub path: PathBuf,
}

impl Installer {
    pub fn prepare() -> std::io::Result<Self> {
        let dir = tempfile::Builder::new().prefix("artcraft-update-").tempdir()?;
        #[cfg(windows)]
        let path = {
            let path = dir.path().join("update-app.ps1");
            // Windows PowerShell 5.1 needs a BOM for UTF-8 strings on Korean Windows.
            let script = UPDATE_SCRIPT_PS1.trim_start_matches('\u{feff}');
            std::fs::write(&path, format!("\u{feff}{script}"))?;
            std::fs::write(dir.path().join("version.json"), include_bytes!("../../../version.json"))?;
            std::fs::write(
                dir.path().join("WindowsPackages.psm1"),
                include_bytes!("../../../scripts/WindowsPackages.psm1"),
            )?;
            path
        };
        #[cfg(not(windows))]
        let path = {
            let path = dir.path().join("update-app.sh");
            std::fs::write(&path, UPDATE_SCRIPT_SH)?;
            path
        };
        Ok(Self { _dir: dir, path })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concurrent_installers_have_independent_files_and_clean_up() {
        let first = Installer::prepare().unwrap();
        let second = Installer::prepare().unwrap();
        let path = first.path.clone();
        assert_ne!(path, second.path);
        #[cfg(windows)]
        assert!(path.with_file_name("WindowsPackages.psm1").is_file());
        drop(first);
        assert!(!path.exists());
        assert!(second.path.is_file());
    }
}
