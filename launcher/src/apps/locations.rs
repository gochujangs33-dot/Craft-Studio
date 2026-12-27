//! Only a new, private child of the chosen parent can become a managed app.
use std::{fs, io, path::Path};

const OWNER: &str = ".artcraft-install";

pub fn direct_install_dir(dir: &Path, id: &str) -> bool {
    dir.file_name() == Some(id.as_ref())
        && dir
            .parent()
            .and_then(|p| p.canonicalize().ok())
            .is_some_and(|base| {
                dir.canonicalize()
                    .is_ok_and(|target| target == base.join(id))
            })
}

pub fn owned_install(dir: &Path, id: &str) -> bool {
    direct_install_dir(dir, id) && fs::read_to_string(dir.join(OWNER)).is_ok_and(|s| s == id)
}

pub fn prepare_install(dir: &Path, id: &str, external: bool) -> io::Result<()> {
    if !external {
        return fs::create_dir_all(dir);
    }
    if !owned_install(dir, id) {
        fs::create_dir(dir)?;
        fs::write(dir.join(OWNER), id)?;
    }
    Ok(())
}

pub fn overlaps(a: &Path, b: &Path) -> bool {
    fn normalized(p: &Path) -> std::path::PathBuf {
        if let Ok(real) = p.canonicalize() {
            return real;
        }
        match (p.parent(), p.file_name()) {
            (Some(parent), Some(leaf)) => normalized(parent).join(leaf),
            _ => p.to_owned(),
        }
    }
    let (a, b) = (normalized(a), normalized(b));
    a.starts_with(&b) || b.starts_with(&a)
}

pub fn copy_install(src: &Path, dst: &Path, id: &str) -> io::Result<()> {
    if overlaps(src, dst) || dst.try_exists()? {
        return Err(io::Error::from(io::ErrorKind::AlreadyExists));
    }
    let temp = tempfile::Builder::new()
        .prefix(".artcraft-copy-")
        .tempdir_in(dst.parent().unwrap())?;
    #[cfg(target_os = "macos")]
    {
        // Preserve signatures, resource forks and framework links in .app bundles.
        let status = std::process::Command::new("/usr/bin/ditto")
            .arg(src)
            .arg(temp.path())
            .status()?;
        if !status.success() {
            return Err(io::Error::other("ditto failed"));
        }
    }
    #[cfg(not(target_os = "macos"))]
    copy_files(src, temp.path())?;
    fs::write(temp.path().join(OWNER), id)?;
    fs::rename(temp.path(), dst)
}

#[cfg(not(target_os = "macos"))]
fn copy_files(src: &Path, dst: &Path) -> io::Result<()> {
    for item in fs::read_dir(src)? {
        let entry = item?;
        let to = dst.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_file() {
            fs::copy(entry.path(), to)?;
        } else if kind.is_dir()
            && entry.path().canonicalize()?.parent() == Some(src.canonicalize()?.as_path())
        {
            fs::create_dir(&to)?;
            copy_files(&entry.path(), &to)?;
        } else {
            return Err(io::Error::other("Unsupported link in app directory"));
        }
    }
    Ok(())
}
