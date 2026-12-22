use super::{extensions_for, AppEntry, OPEN_WITH_ONLY, SKIP_COMPLETELY};
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

const LSREGISTER: &str =
    "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister";

fn ls_plist_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(
        PathBuf::from(home)
            .join("Library/Preferences/com.apple.LaunchServices/com.apple.launchservices.secure.plist"),
    )
}

fn stamp_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join("Library/Application Support/ArtCraftStudio/.assoc_stamp"))
}

fn read_plist_json(path: &Path) -> Option<Value> {
    let out = Command::new("/usr/bin/plutil")
        .args(["-convert", "json", "-o", "-"])
        .arg(path)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    serde_json::from_slice(&out.stdout).ok()
}

fn write_plist_json(path: &Path, val: &Value) -> bool {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("json.tmp");
    let Ok(bytes) = serde_json::to_vec(val) else {
        return false;
    };
    if std::fs::write(&tmp, bytes).is_err() {
        return false;
    }
    let ok = Command::new("/usr/bin/plutil")
        .args(["-convert", "binary1", "-o"])
        .arg(path)
        .arg(&tmp)
        .status()
        .is_ok_and(|s| s.success());
    let _ = std::fs::remove_file(&tmp);
    ok
}

fn bundle_id_of(app_bundle: &Path) -> Option<String> {
    let info = app_bundle.join("Contents/Info.plist");
    let val = read_plist_json(&info)?;
    val.get("CFBundleIdentifier")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}

fn lsregister_app(app_bundle: &Path) {
    if Path::new(LSREGISTER).exists() {
        let _ = Command::new(LSREGISTER).args(["-f"]).arg(app_bundle).status();
    }
}

fn flush_ls_prefs() {
    let _ = Command::new("/usr/bin/defaults")
        .args(["read", "com.apple.LaunchServices/com.apple.launchservices.secure"])
        .output();
}

fn current_stamp(entries: &[AppEntry]) -> String {
    let exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let first_app = entries
        .iter()
        .filter_map(|e| e.exe.as_ref())
        .find(|p| p.exists() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("app")))
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    format!("{}|{}|{}", env!("CARGO_PKG_VERSION"), exe, first_app)
}

pub fn register_all(entries: &[AppEntry]) -> (usize, usize) {
    let Some(plist_path) = ls_plist_path() else {
        return (0, 0);
    };

    // Register launcher .app bundle itself if running inside one
    if let Ok(cur) = std::env::current_exe() {
        if let Some(bundle) = cur.ancestors().find(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("app"))) {
            lsregister_app(bundle);
        }
    }

    let mut root = read_plist_json(&plist_path).unwrap_or_else(|| json!({}));
    let Some(root_obj) = root.as_object_mut() else {
        return (0, 0);
    };
    let handlers = root_obj
        .entry("LSHandlers")
        .or_insert_with(|| Value::Array(Vec::new()));
    if !handlers.is_array() {
        *handlers = Value::Array(Vec::new());
    }

    // Collect all Craft bundle IDs so re-running updates our own entries cleanly
    let mut craft_bundle_ids: HashSet<String> = HashSet::new();
    let mut app_bundles: Vec<(&AppEntry, PathBuf, String)> = Vec::new();
    for app in entries {
        let Some(exe) = app.exe.as_ref() else { continue };
        if !exe.exists() || !exe.extension().is_some_and(|e| e.eq_ignore_ascii_case("app")) {
            continue;
        }
        lsregister_app(exe);
        if let Some(bid) = bundle_id_of(exe) {
            craft_bundle_ids.insert(bid.clone());
            app_bundles.push((app, exe.clone(), bid));
        }
    }

    let Some(arr) = handlers.as_array_mut() else {
        return (0, 0);
    };

    let mut defaults = 0usize;
    let mut open_with = 0usize;

    for (app, _bundle, bid) in &app_bundles {
        for ext in extensions_for(app) {
            let ext_l = ext.trim().trim_start_matches('.').to_ascii_lowercase();
            if ext_l.is_empty() || SKIP_COMPLETELY.contains(&ext_l.as_str()) {
                continue;
            }
            if OPEN_WITH_ONLY.contains(&ext_l.as_str()) {
                open_with += 1;
                continue;
            }

            let existing_idx = arr.iter().position(|item| {
                item.get("LSHandlerContentTag").and_then(|v| v.as_str())
                    .is_some_and(|t| t.eq_ignore_ascii_case(&ext_l))
                    && item.get("LSHandlerContentTagClass").and_then(|v| v.as_str())
                        == Some("public.filename-extension")
            });

            if let Some(idx) = existing_idx {
                let current_role = arr[idx]
                    .get("LSHandlerRoleAll")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if !current_role.is_empty() && !craft_bundle_ids.contains(current_role) {
                    // Already claimed by another macOS app; do not hijack.
                    open_with += 1;
                    continue;
                }
                arr[idx] = json!({
                    "LSHandlerContentTag": ext_l,
                    "LSHandlerContentTagClass": "public.filename-extension",
                    "LSHandlerRoleAll": bid,
                    "LSHandlerPreferredVersions": { "LSHandlerRoleAll": "-" }
                });
                defaults += 1;
            } else {
                arr.push(json!({
                    "LSHandlerContentTag": ext_l,
                    "LSHandlerContentTagClass": "public.filename-extension",
                    "LSHandlerRoleAll": bid,
                    "LSHandlerPreferredVersions": { "LSHandlerRoleAll": "-" }
                }));
                defaults += 1;
            }
        }
    }

    if write_plist_json(&plist_path, &root) {
        flush_ls_prefs();
    }
    if let Some(sp) = stamp_path() {
        if let Some(p) = sp.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        let _ = std::fs::write(&sp, current_stamp(entries));
    }
    (defaults, open_with)
}

pub fn ensure_registered_for_current_path(entries: &[AppEntry]) -> bool {
    let has_app = entries
        .iter()
        .any(|e| e.exe.as_ref().is_some_and(|p| p.exists() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("app"))));
    if !has_app {
        return false;
    }
    let expected = current_stamp(entries);
    let matches = stamp_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .is_some_and(|s| s == expected);
    if matches {
        false
    } else {
        let (d, o) = register_all(entries);
        crate::apps::log(&format!(
            "auto-registered macOS file associations: {d} defaults, {o} open-with"
        ));
        true
    }
}

pub fn unregister_all(entries: &[AppEntry]) -> usize {
    let Some(plist_path) = ls_plist_path() else {
        return 0;
    };
    let mut craft_ids: HashSet<String> = HashSet::new();
    craft_ids.insert("com.artcraft.studio".to_string());
    for app in entries {
        if let Some(exe) = app.exe.as_ref() {
            if exe.extension().is_some_and(|e| e.eq_ignore_ascii_case("app")) {
                if let Some(bid) = bundle_id_of(exe) {
                    craft_ids.insert(bid);
                }
            }
        }
    }
    let mut removed_apps = 0usize;
    if let Some(mut root) = read_plist_json(&plist_path) {
        if let Some(Map { .. }) = root.as_object() {
            if let Some(arr) = root.get_mut("LSHandlers").and_then(|v| v.as_array_mut()) {
                let before = arr.len();
                arr.retain(|item| {
                    let role = item
                        .get("LSHandlerRoleAll")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    !craft_ids.contains(role)
                });
                if arr.len() < before {
                    removed_apps = before - arr.len();
                    if write_plist_json(&plist_path, &root) {
                        flush_ls_prefs();
                    }
                }
            }
        }
    }
    if let Some(sp) = stamp_path() {
        let _ = std::fs::remove_file(sp);
    }
    removed_apps
}
