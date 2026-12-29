//! CardCraft is a local HTML document, not a native executable or a hosted service.
//! Use only a manifest compiled into the launcher, even when the app catalog is synced.
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::Stdio,
    sync::OnceLock,
};

pub const ID: &str = "cardcraft";
const FILE: &str = "CardCraft.html";

#[derive(Deserialize)]
pub struct Package {
    pub version: String,
    release: String,
    bytes: u64,
    sha256: String,
}

pub fn manifest() -> &'static Package {
    static PACKAGE: OnceLock<Package> = OnceLock::new();
    PACKAGE.get_or_init(|| {
        let data: serde_json::Value =
            serde_json::from_str(include_str!("../../version.json")).unwrap();
        serde_json::from_value(data["apps"][ID].clone()).unwrap()
    })
}

fn verify(path: &Path) -> io::Result<()> {
    let pkg = manifest();
    let info = path.symlink_metadata()?;
    if !info.is_file() || info.len() != pkg.bytes {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "CardCraft size mismatch",
        ));
    }
    let mut f = fs::File::open(path)?;
    let mut sha = Sha256::new();
    io::copy(&mut f, &mut sha)?;
    if format!("{:x}", sha.finalize()) != pkg.sha256 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "CardCraft SHA-256 mismatch",
        ));
    }
    Ok(())
}

pub fn installed(dir: &Path) -> Option<PathBuf> {
    let path = dir.join(FILE);
    let info = path.symlink_metadata().ok()?;
    (info.is_file() && info.len() == manifest().bytes).then_some(path)
}

pub fn open(path: &Path) -> io::Result<()> {
    verify(path)?;
    let absolute = path.canonicalize()?;
    webbrowser::open(absolute.to_str().ok_or(io::ErrorKind::InvalidInput)?)
}

fn install(dir: &Path, mut src: impl Read, mut progress: impl FnMut(f32)) -> io::Result<()> {
    let pkg = manifest();
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    let mut buf = vec![0u8; 128 * 1024];
    let mut bytes = 0u64;
    loop {
        let n = src.read(&mut buf)?;
        if n == 0 {
            break;
        }
        bytes += n as u64;
        if bytes > pkg.bytes {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Oversized CardCraft download",
            ));
        }
        file.write_all(&buf[..n])?;
        progress((bytes as f32 / pkg.bytes as f32 * 0.94).max(0.02));
    }
    file.flush()?;
    verify(file.path())?;
    file.persist_noclobber(dir.join(FILE))?;
    progress(1.);
    Ok(())
}

pub fn download(dir: &Path, progress: impl FnMut(f32)) -> io::Result<()> {
    let dest = dir.join(FILE);
    if dest.try_exists()? {
        return verify(&dest);
    }
    let url = format!(
        "https://github.com/{}/releases/download/{}/{}",
        crate::updater::SUITE_REPO,
        manifest().release,
        FILE
    );
    let mut curl = crate::updater::silent_command(if cfg!(windows) { "curl.exe" } else { "curl" })
        .args([
            "--disable",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--fail",
            "--silent",
            "--location",
            "--max-time",
            "600",
            &url,
        ])
        .stdout(Stdio::piped())
        .spawn()?;
    let source = curl.stdout.take().unwrap();
    let result = install(dir, source, progress);
    let status = curl.wait()?;
    if !status.success() && result.is_err() {
        return Err(io::Error::other(format!(
            "CardCraft download failed ({status})"
        )));
    }
    result
}

// Never recursively delete a browser download directory. Keep projects, images and unknown files.
pub fn uninstall(dir: &Path) -> io::Result<()> {
    let file = dir.join(FILE);
    verify(&file)?;
    fs::remove_file(file)?;
    let _ = fs::remove_dir(dir);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrupt_or_truncated_packages_cannot_be_installed() {
        let root = tempfile::tempdir().unwrap();
        assert!(install(root.path(), b"partial".as_slice(), |_| {}).is_err());
        assert_eq!(root.path().read_dir().unwrap().count(), 0);
        let path = root.path().join(FILE);
        fs::write(&path, b"user file").unwrap();
        assert!(uninstall(root.path()).is_err());
        assert_eq!(fs::read(path).unwrap(), b"user file");
    }

    #[test]
    fn package_matches_embedded_manifest_and_keeps_projects() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../CardCraft/out/CardCraft.html");
        if !src.is_file() && std::env::var_os("CARDCRAFT_TEST_PACKAGE").is_none() {
            return;
        }
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("외장 드라이브 #1").join(ID);
        fs::create_dir_all(&dir).unwrap();
        let mut pct = 0.;
        install(&dir, fs::File::open(&src).unwrap(), |f| pct = f).unwrap();
        assert_eq!(pct, 1.);
        let path = installed(&dir).unwrap();
        verify(&path).unwrap();
        let registry: crate::apps::Registry =
            serde_json::from_str(include_str!("../../registry.json")).unwrap();
        let meta = registry.apps.iter().find(|a| a.id == ID).unwrap();
        assert!(meta.managed_by_launcher());
        for os in ["windows", "macos"] {
            assert_eq!(meta.install_bytes[os], manifest().bytes);
        }
        let project = dir.join("work.cardcraft");
        fs::write(&project, b"draft").unwrap();
        uninstall(&dir).unwrap();
        assert!(installed(&dir).is_none());
        assert_eq!(fs::read(project).unwrap(), b"draft");
    }
}
