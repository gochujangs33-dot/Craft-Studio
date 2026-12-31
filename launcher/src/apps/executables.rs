//! Detect launchable binaries and complete macOS bundles.

use std::path::{Path, PathBuf};

fn nonempty_file(path: &Path) -> bool {
    path.metadata().is_ok_and(|m| m.is_file() && m.len() > 0)
}

#[cfg(any(target_os = "macos", test))]
pub(super) fn complete_bundle(path: &Path) -> bool {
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

pub(super) fn detect_exe(dir: &Path, id: &str, hint: Option<&str>, custom: bool) -> Option<PathBuf> {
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
