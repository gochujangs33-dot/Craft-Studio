//! Install detection: locating app folders, executables, custom mods and SavedFiles.

#[allow(unused_imports)]
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Status {
    NotInstalled,
    Installed,
    Running,
}

#[derive(Clone)]
pub struct AppEntry {
    pub meta: AppMeta,
    pub dir: PathBuf,
    pub exe: Option<PathBuf>,
    pub version: Option<String>,
    #[allow(dead_code)]
    pub date: Option<String>,
    pub size_bytes: u64,
    pub status: Status,
    pub is_custom_mod: bool,
    pub save_dir: PathBuf,
}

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

pub fn scan(reg: &Registry, apps_dir: &Path, exe_dir: &Path, saves_base: &Path) -> Vec<AppEntry> {
    let custom_base = find_custom_apps_dir(exe_dir);

    // One app's detection: exe search, version, size. Pure per-app work, so it runs in parallel.
    let scan_one = |meta: &AppMeta| -> AppEntry {
        let app_name = meta.name();
        let app_save_dir = saves_base.join(&app_name);

        // 1. Check custom modified binary in custom_apps/<id>/
        let custom_app_dir = custom_base.join(&meta.id);
        let custom_exe = detect_exe(&custom_app_dir, &meta.id, None, true);

        #[cfg(target_os = "macos")]
        let mut candidates = Vec::new();
        #[cfg(not(target_os = "macos"))]
        #[allow(unused_mut)]
        let mut candidates = vec![apps_dir.join(&meta.id), exe_dir.join("apps").join(&meta.id)];

        #[cfg(target_os = "macos")]
        {
            // 1. User Application Support directory (updated/downloaded versions take priority!)
            if let Some(home) = std::env::var_os("HOME") {
                candidates.push(PathBuf::from(home).join("Library/Application Support/ArtCraftStudio/apps").join(&meta.id));
            }

            // 2. Portable apps folder next to .app bundle
            if let Some(parent) = exe_dir.parent().and_then(|p| p.parent()).and_then(|p| p.parent()) {
                candidates.push(parent.join("apps").join(&meta.id));
            }

            // 3. apps_dir next to executable
            candidates.push(apps_dir.join(&meta.id));

            // 4. Resources inside .app bundle (factory pre-installed base versions)
            candidates.push(exe_dir.join("../Resources/apps").join(&meta.id));
            candidates.push(exe_dir.join("../../Resources/apps").join(&meta.id));

            // 5. Standard macOS /Applications folders (e.g. /Applications/HOP.app, /Applications/hop.app)
            for app_base in ["/Applications", "/System/Applications"] {
                let base = PathBuf::from(app_base);
                candidates.push(base.join(&meta.id));
                candidates.push(base.join(format!("{}.app", meta.id)));
                candidates.push(base.join(format!("{}.app", meta.id.to_uppercase())));
                candidates.push(base.join(format!("{}.app", meta.name())));
                candidates.push(base.join(format!("{}.app", meta.prefix)));
            }
            if let Some(home) = std::env::var_os("HOME") {
                let uapps = PathBuf::from(home).join("Applications");
                candidates.push(uapps.join(&meta.id));
                candidates.push(uapps.join(format!("{}.app", meta.id)));
                candidates.push(uapps.join(format!("{}.app", meta.id.to_uppercase())));
                candidates.push(uapps.join(format!("{}.app", meta.name())));
                candidates.push(uapps.join(format!("{}.app", meta.prefix)));
            }
        }

        let mut official_exe = None;
        let mut official_dir = apps_dir.join(&meta.id);
        let mut found_dir = None;

        for cand in candidates {
            if let Some(found_exe) = detect_exe(&cand, &meta.id, meta.exe.as_deref(), false) {
                official_exe = Some(found_exe);
                official_dir = cand.clone();
                found_dir = Some(cand);
                break;
            }
        }

        // Updates never write into a signed bundle or system Applications directory.
        if !official_dir.starts_with(apps_dir) {
            official_dir = apps_dir.join(&meta.id);
        }
        // Ensure destination directory for updating/installing is writable
        if official_dir.exists() && !is_dir_writable(&official_dir) {
            official_dir = get_writable_app_dir(apps_dir, &meta.id);
        }

        let (exe, dir, is_custom_mod) = if let Some(ce) = custom_exe {
            (Some(ce), custom_app_dir, true)
        } else {
            (official_exe, official_dir, false)
        };

        if exe.is_some() {
            let _ = std::fs::create_dir_all(&app_save_dir);
        }
        let version_file = dir.join(".version");
        let mut version = std::fs::read_to_string(&version_file).ok().map(|s| s.trim().to_string());
        if version.is_none() {
            if let Some(fd) = &found_dir {
                let cand_ver = fd.join(".version");
                version = std::fs::read_to_string(&cand_ver).ok().map(|s| s.trim().to_string());
            }
        }
        let date = std::fs::metadata(&version_file)
            .or_else(|_| exe.as_ref().map(std::fs::metadata).unwrap_or_else(|| std::fs::metadata(&dir)))
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| fmt_date(d.as_secs()));
        let size_bytes = if exe.is_some() { dir_size(&dir) } else { 0 };

        AppEntry {
            status: if exe.is_some() { Status::Installed } else { Status::NotInstalled },
            meta: meta.clone(),
            dir,
            exe,
            version,
            date,
            size_bytes,
            is_custom_mod,
            save_dir: app_save_dir,
        }
    };

    // Each app walks its own folder tree (exe search + dir_size); scanning them on separate
    // threads cuts startup / rescan time roughly by the number of cores.
    let mut out: Vec<AppEntry> = std::thread::scope(|s| {
        let handles: Vec<_> = reg.apps.iter()
            .filter(|meta| cfg!(windows) || !meta.windows_only)
            .map(|meta| s.spawn(|| scan_one(meta)))
            .collect();
        handles.into_iter().map(|h| h.join().expect("app scan thread panicked")).collect()
    });
    out.sort_by_key(|e| e.meta.order);
    out
}

fn nonempty_file(path: &Path) -> bool {
    path.metadata().is_ok_and(|m| m.is_file() && m.len() > 0)
}

#[cfg(any(target_os = "macos", test))]
fn complete_bundle(path: &Path) -> bool {
    nonempty_file(&path.join("Contents/Info.plist"))
        && std::fs::read_dir(path.join("Contents/MacOS")).is_ok_and(|files| {
            files.flatten().any(|file| {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    if !file.metadata().is_ok_and(|m| m.permissions().mode() & 0o111 != 0) {
                        return false;
                    }
                }
                nonempty_file(&file.path())
            })
        })
}

fn detect_exe(dir: &Path, id: &str, hint: Option<&str>, custom: bool) -> Option<PathBuf> {
    const SKIP: [&str; 8] = ["cli", "uninst", "crash", "helper", "update", "server", "setup", "install"];

    // If the path itself is already an executable or .app bundle
    if dir.is_dir() && dir.extension().is_some_and(|e| e.eq_ignore_ascii_case("app")) {
        #[cfg(target_os = "macos")]
        return complete_bundle(dir).then(|| dir.to_path_buf());
        #[cfg(not(target_os = "macos"))]
        return None;
    }
    #[cfg(not(target_os = "macos"))]
    if let Some(h) = hint {
        let p = dir.join(h);
        if nonempty_file(&p) && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) {
            return Some(p);
        }
    }
    #[cfg(target_os = "macos")]
    let _ = hint; // The registry's exe hints are Windows filenames.
    let mut cands = Vec::new();
    collect_exes(dir, 0, &mut cands);
    let want_exe = format!("{id}.exe");
    let want_app = format!("{id}.app");

    // Prefer the exact app name. Helper and CLI binaries are not launch targets.
    if let Some(p) = cands.iter().find(|p| {
        p.file_name().is_some_and(|n| {
            let s = n.to_string_lossy();
            s.eq_ignore_ascii_case(&want_exe)
                || s.eq_ignore_ascii_case(&want_app)
                || s.eq_ignore_ascii_case(id)
        })
    }) {
        return Some(p.clone());
    }

    // Filter out helper/cli/uninstaller binaries
    let filtered: Vec<_> = cands
        .into_iter()
        .filter(|p| {
            let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            !SKIP.iter().any(|s| n.contains(s))
        })
        .collect();

    // 2. Exact startswith on filtered non-cli binaries
    if let Some(p) = filtered.iter().find(|p| {
        p.file_name().is_some_and(|n| {
            n.to_string_lossy().to_lowercase().starts_with(&id.to_lowercase())
        })
    }) {
        return Some(p.clone());
    }

    // 3. On macOS, any .app bundle that wasn't skipped
    #[cfg(target_os = "macos")]
    if let Some(app) = filtered.iter().find(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("app"))) {
        return Some(app.clone());
    }

    // A leftover helper, installer or unrelated executable must not turn an
    // incomplete download into an installed app. Custom builds are handled separately.
    if custom { filtered.into_iter().min_by_key(|p| p.components().count()) } else { None }
}

fn collect_exes(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    if depth > 3 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for ent in rd.flatten() {
        let p = ent.path();
        if p.is_dir() {
            if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("app")) {
                #[cfg(target_os = "macos")]
                if complete_bundle(&p) {
                    out.push(p);
                }
            } else {
                collect_exes(&p, depth + 1, out);
            }
        } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) {
            #[cfg(not(target_os = "macos"))]
            if nonempty_file(&p) {
                out.push(p);
            }
        } else {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if let Ok(m) = ent.metadata() {
                    if m.is_file() {
                        if m.len() > 0 && m.permissions().mode() & 0o111 != 0 && p.extension().is_none() {
                            out.push(p);
                        }
                    }
                }
            }
        }
    }
}

fn dir_size(dir: &Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(dir) else { return 0 };
    rd.flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => dir_size(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_or_partial_binaries_do_not_count_as_installed() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path();
        for file in ["editor-cli.exe", "other.exe", ".version"] {
            std::fs::write(folder.join(file), b"unrelated").unwrap();
        }
        std::fs::write(folder.join("editor.exe"), b"").unwrap();
        assert!(detect_exe(folder, "editor", Some("editor.exe"), false).is_none());
        let mac = folder.join("Editor.app");
        let binary = mac.join("Contents/MacOS/Editor");
        std::fs::create_dir_all(binary.parent().unwrap()).unwrap();
        assert!(!complete_bundle(&mac));
        std::fs::write(mac.join("Contents/Info.plist"), b"plist").unwrap();
        assert!(!complete_bundle(&mac));
        std::fs::write(&binary, b"test").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        assert!(complete_bundle(&mac));
        #[cfg(windows)]
        {
            assert!(detect_exe(folder, "editor", None, false).is_none());
            assert_eq!(detect_exe(folder, "editor", None, true), Some(folder.join("other.exe")));
        }
        #[cfg(target_os = "macos")]
        assert_eq!(detect_exe(folder, "editor", Some("editor.exe"), false), Some(mac));
    }

    #[test]
    fn removal_requires_separate_install_and_project_trees() {
        let root = data_dir().join("removal");
        let app = root.join("apps/photocraft");
        let saves = root.join("SavedFiles");
        let custom = root.join("custom_apps");
        let projects = app.join("projects");
        for p in [&saves, &custom, &projects] {
            std::fs::create_dir_all(p).unwrap();
        }
        assert!(is_removable_app_dir(&app, "photocraft", &saves, &custom));
        assert!(!is_removable_app_dir(&app, "photocraft", &projects, &custom));
        assert!(!is_removable_app_dir(&app, "photocraft", &saves, &app));
        assert!(!is_removable_app_dir(&app, "other", &saves, &custom));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn registry_ids_are_directory_names() {
        let mut reg: serde_json::Value = serde_json::from_str(include_str!("../../../registry.json")).unwrap();
        assert!(serde_json::from_value::<Registry>(reg.clone()).is_ok());
        for invalid in ["", ".", "..", "../SavedFiles", "a/b", r"C:\apps", r"a\b"] {
            reg["apps"][0]["id"] = invalid.into();
            assert!(serde_json::from_value::<Registry>(reg.clone()).is_err());
        }
    }
}
