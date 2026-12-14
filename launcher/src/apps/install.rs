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

/// Helper to test if a directory is writable
pub fn is_dir_writable(dir: &Path) -> bool {
    let test_dir = if dir.exists() {
        dir.to_path_buf()
    } else {
        dir.parent().unwrap_or(dir).to_path_buf()
    };
    if std::fs::create_dir_all(&test_dir).is_ok() {
        let test_file = test_dir.join(".artcraft_write_test");
        if std::fs::write(&test_file, b"ok").is_ok() {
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

/// Looks for `apps/` (installed layout) or `dist/apps/` (dev layout) walking up from the exe.
pub fn find_apps_dir(exe_dir: &Path) -> PathBuf {
    let mut cur = Some(exe_dir);
    for _ in 0..5 {
        let Some(p) = cur else { break };
        for cand in [
            p.join("apps"),
            p.join("dist").join("apps"),
            p.join("Resources").join("apps"),
            p.join("Contents").join("Resources").join("apps"),
        ] {
            if cand.is_dir() {
                return cand;
            }
        }
        cur = p.parent();
    }

    #[cfg(target_os = "macos")]
    {
        // Check user application support directory
        if let Some(home) = std::env::var_os("HOME") {
            let app_sup = PathBuf::from(home).join("Library/Application Support/ArtCraftStudio/apps");
            if app_sup.is_dir() {
                return app_sup;
            }
        }
        // If inside an .app bundle (Contents/MacOS), check Contents/Resources/apps
        let res_apps = exe_dir.join("../Resources/apps");
        if res_apps.is_dir() {
            return res_apps;
        }
    }

    exe_dir.join("apps")
}

/// Base folder where user modified files and projects are saved (`<exe_dir>/SavedFiles`).
pub fn find_saves_dir(exe_dir: &Path) -> PathBuf {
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
    let _ = std::fs::create_dir_all(&saves);
    saves
}

/// Folder where user can place custom-modified app binaries (`<exe_dir>/custom_apps/<id>/`).
pub fn find_custom_apps_dir(exe_dir: &Path) -> PathBuf {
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
    let _ = std::fs::create_dir_all(&custom);
    custom
}

pub fn scan(reg: &Registry, apps_dir: &Path, exe_dir: &Path, saves_base: &Path) -> Vec<AppEntry> {
    let custom_base = find_custom_apps_dir(exe_dir);

    // One app's detection: exe search, version, size. Pure per-app work, so it runs in parallel.
    let scan_one = |meta: &AppMeta| -> AppEntry {
        let app_name = meta.name();
        let app_save_dir = saves_base.join(&app_name);
        let _ = std::fs::create_dir_all(&app_save_dir);

        // 1. Check custom modified binary in custom_apps/<id>/
        let custom_app_dir = custom_base.join(&meta.id);
        let custom_exe = detect_exe(&custom_app_dir, &meta.id, None);

        #[cfg(target_os = "macos")]
        let mut candidates = Vec::new();
        #[cfg(not(target_os = "macos"))]
        #[allow(unused_mut)]
        let mut candidates = vec![
            apps_dir.join(&meta.id),
        ];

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
            if let Some(found_exe) = detect_exe(&cand, &meta.id, meta.exe.as_deref()) {
                official_exe = Some(found_exe);
                official_dir = cand.clone();
                found_dir = Some(cand);
                break;
            }
        }

        // Ensure destination directory for updating/installing is writable
        if !is_dir_writable(&official_dir) {
            official_dir = get_writable_app_dir(apps_dir, &meta.id);
        }

        let (exe, dir, is_custom_mod) = if let Some(ce) = custom_exe {
            (Some(ce), custom_app_dir, true)
        } else {
            (official_exe, official_dir, false)
        };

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
        let handles: Vec<_> = reg.apps.iter().map(|meta| s.spawn(|| scan_one(meta))).collect();
        handles.into_iter().map(|h| h.join().expect("app scan thread panicked")).collect()
    });
    out.sort_by_key(|e| e.meta.order);
    out
}

fn detect_exe(dir: &Path, id: &str, hint: Option<&str>) -> Option<PathBuf> {
    const SKIP: [&str; 8] = ["cli", "uninst", "crash", "helper", "update", "server", "setup", "install"];

    // If the path itself is already an executable or .app bundle
    if dir.is_dir() && dir.extension().is_some_and(|e| e.eq_ignore_ascii_case("app")) {
        return Some(dir.to_path_buf());
    }
    if let Some(h) = hint {
        let p = dir.join(h);
        if p.is_file() || (p.is_dir() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("app"))) {
            return Some(p);
        }
    }
    let mut cands = Vec::new();
    collect_exes(dir, 0, &mut cands);
    let want_exe = format!("{id}.exe");
    let want_app = format!("{id}.app");

    // 1. Exact name match (highest priority: wordcraft.exe, wordcraft.app, wordcraft)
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

    // 4. Fallback to shallowest non-skipped executable
    filtered.into_iter().min_by_key(|p| p.components().count())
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
                out.push(p);
            } else {
                collect_exes(&p, depth + 1, out);
            }
        } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) {
            out.push(p);
        } else {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if let Ok(m) = ent.metadata() {
                    if m.is_file() {
                        let is_exec = m.permissions().mode() & 0o111 != 0;
                        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase();
                        let is_doc = matches!(ext.as_str(), "txt" | "md" | "json" | "png" | "ico" | "icns" | "plist" | "log" | "version");
                        if is_exec || !is_doc {
                            if !is_exec {
                                let mut perms = m.permissions();
                                perms.set_mode(perms.mode() | 0o755);
                                let _ = std::fs::set_permissions(&p, perms);
                            }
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
