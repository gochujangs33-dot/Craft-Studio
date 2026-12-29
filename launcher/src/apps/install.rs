//! Install detection: locating app folders, executables, custom mods and SavedFiles.

#[allow(unused_imports)]
use super::*;
use super::executables::detect_exe;
#[cfg(test)]
use super::executables::complete_bundle;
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

pub fn installed_executable(dir: &Path, meta: &AppMeta) -> Option<PathBuf> {
    if meta.id == crate::cardcraft::ID {
        crate::cardcraft::installed(dir)
    } else if crate::ai::pack(&meta.id).is_some() {
        crate::ai::installed(dir, &meta.id)
    } else {
        detect_exe(dir, &meta.id, meta.exe.as_deref(), false)
    }
}

pub fn scan(reg: &Registry, apps_dir: &Path, exe_dir: &Path, saves_base: &Path, roots: &HashMap<String, PathBuf>) -> Vec<AppEntry> {
    let custom_base = find_custom_apps_dir(exe_dir);

    // One app's detection: exe search, version, size. Pure per-app work, so it runs in parallel.
    let scan_one = |meta: &AppMeta| -> AppEntry {
        let selected = roots.get(&meta.id).filter(|p| p.is_absolute());
        let apps_dir = selected.map_or(apps_dir, PathBuf::as_path);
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

        // Never adopt a different copy if a selected external volume is offline.
        if selected.is_some() {
            let target = apps_dir.join(&meta.id);
            candidates.clear();
            if owned_install(&target, &meta.id) {
                candidates.push(target);
            }
        }
        for cand in candidates {
            if let Some(found_exe) = installed_executable(&cand, meta) {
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
        if selected.is_none() && official_dir.exists() && !is_dir_writable(&official_dir) {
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
        if meta.id == crate::cardcraft::ID && exe.is_some() && !is_custom_mod {
            version = Some(crate::cardcraft::manifest().version.clone());
        }
        let date = std::fs::metadata(&version_file)
            .or_else(|_| exe.as_ref().map(std::fs::metadata).unwrap_or_else(|| std::fs::metadata(&dir)))
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| fmt_date(d.as_secs()));
        // A bundle in /Applications may have a different writable update destination.
        let size_bytes = if is_custom_mod {
            dir_size(&dir)
        } else {
            found_dir.as_deref().map_or(0, dir_size)
        };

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
