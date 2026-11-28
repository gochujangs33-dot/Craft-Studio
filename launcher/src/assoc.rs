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

#[cfg(target_os = "windows")]
mod imp {
    use super::{extensions_for, AppEntry, OPEN_WITH_ONLY, SKIP_COMPLETELY};
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyW, RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW,
        RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CLASSES_ROOT, HKEY_CURRENT_USER,
        KEY_READ, KEY_WRITE, REG_NONE, REG_SZ,
    };
    use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    fn from_wide_bytes(buf: &[u8]) -> String {
        let u16s: Vec<u16> = buf
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|&w| w != 0)
            .collect();
        String::from_utf16_lossy(&u16s)
    }

    fn query_sz(root: HKEY, subkey: &str, value_name: &str) -> Option<String> {
        let sub_w = to_wide(subkey);
        let val_w = to_wide(value_name);
        let mut hkey: HKEY = null_mut();
        let rc = unsafe { RegOpenKeyExW(root, sub_w.as_ptr(), 0, KEY_READ, &mut hkey) };
        if rc != ERROR_SUCCESS {
            return None;
        }
        let mut typ: u32 = 0;
        let mut size: u32 = 0;
        let rc2 = unsafe { RegQueryValueExW(hkey, val_w.as_ptr(), null(), &mut typ, null_mut(), &mut size) };
        if rc2 != ERROR_SUCCESS || size == 0 {
            unsafe { RegCloseKey(hkey) };
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        let rc3 = unsafe { RegQueryValueExW(hkey, val_w.as_ptr(), null(), &mut typ, buf.as_mut_ptr(), &mut size) };
        unsafe { RegCloseKey(hkey) };
        if rc3 != ERROR_SUCCESS || typ != REG_SZ {
            return None;
        }
        Some(from_wide_bytes(&buf[..size as usize]))
    }

    fn set_sz(root: HKEY, subkey: &str, value_name: &str, data: &str) -> bool {
        let sub_w = to_wide(subkey);
        let val_w = to_wide(value_name);
        let data_w = to_wide(data);
        let mut hkey: HKEY = null_mut();
        let rc = unsafe { RegCreateKeyW(root, sub_w.as_ptr(), &mut hkey) };
        if rc != ERROR_SUCCESS {
            return false;
        }
        let byte_len = (data_w.len() * 2) as u32;
        let rc2 = unsafe {
            RegSetValueExW(
                hkey,
                val_w.as_ptr(),
                0,
                REG_SZ,
                data_w.as_ptr() as *const u8,
                byte_len,
            )
        };
        unsafe { RegCloseKey(hkey) };
        rc2 == ERROR_SUCCESS
    }

    fn set_none(root: HKEY, subkey: &str, value_name: &str) -> bool {
        let sub_w = to_wide(subkey);
        let val_w = to_wide(value_name);
        let mut hkey: HKEY = null_mut();
        let rc = unsafe { RegCreateKeyW(root, sub_w.as_ptr(), &mut hkey) };
        if rc != ERROR_SUCCESS {
            return false;
        }
        let rc2 = unsafe { RegSetValueExW(hkey, val_w.as_ptr(), 0, REG_NONE, null(), 0) };
        unsafe { RegCloseKey(hkey) };
        rc2 == ERROR_SUCCESS
    }

    fn has_existing_default(dot_ext: &str) -> bool {
        let uc_key = format!(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\{dot_ext}\\UserChoice"
        );
        if let Some(v) = query_sz(HKEY_CURRENT_USER, &uc_key, "ProgId") {
            if !v.is_empty() {
                return true;
            }
        }
        if let Some(v) = query_sz(HKEY_CLASSES_ROOT, dot_ext, "") {
            if !v.is_empty() && !v.starts_with("ArtCraft.") {
                return true;
            }
        }
        false
    }

    fn notify_shell() {
        unsafe {
            SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, null(), null());
        }
    }

    pub fn register_all(entries: &[AppEntry]) -> (usize, usize) {
        let mut defaults = 0usize;
        let mut open_with = 0usize;

        for app in entries {
            let Some(exe) = app.exe.as_ref() else { continue };
            if !exe.exists() {
                continue;
            }
            let exe_str = exe.to_string_lossy();
            let prog_id = format!("ArtCraft.{}", app.meta.id);
            let doc_title = format!("{} Document", app.meta.name());

            set_sz(HKEY_CURRENT_USER, &format!("Software\\Classes\\{prog_id}"), "", &doc_title);
            set_sz(
                HKEY_CURRENT_USER,
                &format!("Software\\Classes\\{prog_id}\\DefaultIcon"),
                "",
                &format!("\"{exe_str}\",0"),
            );
            set_sz(
                HKEY_CURRENT_USER,
                &format!("Software\\Classes\\{prog_id}\\shell\\open\\command"),
                "",
                &format!("\"{exe_str}\" \"%1\""),
            );

            for ext in extensions_for(app) {
                let ext_l = ext.trim().trim_start_matches('.').to_ascii_lowercase();
                if ext_l.is_empty() || SKIP_COMPLETELY.contains(&ext_l.as_str()) {
                    continue;
                }
                let dot_ext = format!(".{ext_l}");
                set_none(
                    HKEY_CURRENT_USER,
                    &format!("Software\\Classes\\{dot_ext}\\OpenWithProgids"),
                    &prog_id,
                );
                if OPEN_WITH_ONLY.contains(&ext_l.as_str()) || has_existing_default(&dot_ext) {
                    open_with += 1;
                } else {
                    set_sz(
                        HKEY_CURRENT_USER,
                        &format!("Software\\Classes\\{dot_ext}"),
                        "",
                        &prog_id,
                    );
                    defaults += 1;
                }
            }
        }
        notify_shell();
        (defaults, open_with)
    }

    pub fn ensure_registered_for_current_path(entries: &[AppEntry]) -> bool {
        // Check first installed app's registered command; if missing or path changed (e.g. another PC / moved folder), re-register.
        let Some(first) = entries.iter().find(|e| e.exe.as_ref().is_some_and(|p| p.exists())) else {
            return false;
        };
        let exe_str = first.exe.as_ref().unwrap().to_string_lossy();
        let expected = format!("\"{exe_str}\" \"%1\"");
        let cmd_key = format!("Software\\Classes\\ArtCraft.{}\\shell\\open\\command", first.meta.id);
        let needs_update = query_sz(HKEY_CURRENT_USER, &cmd_key, "").as_deref() != Some(expected.as_str());
        if needs_update {
            let (d, o) = register_all(entries);
            crate::apps::log(&format!("auto-registered Windows file associations: {d} defaults, {o} open-with"));
            true
        } else {
            false
        }
    }

    pub fn unregister_all(entries: &[AppEntry]) -> usize {
        let mut removed = 0usize;
        for app in entries {
            let prog_id = format!("ArtCraft.{}", app.meta.id);
            let prog_key = to_wide(&format!("Software\\Classes\\{prog_id}"));
            if unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, prog_key.as_ptr()) } == ERROR_SUCCESS {
                removed += 1;
            }
            for ext in extensions_for(app) {
                let ext_l = ext.trim().trim_start_matches('.').to_ascii_lowercase();
                if ext_l.is_empty() {
                    continue;
                }
                let dot_ext = format!(".{ext_l}");
                let ext_sub = format!("Software\\Classes\\{dot_ext}");
                if query_sz(HKEY_CURRENT_USER, &ext_sub, "").as_deref() == Some(prog_id.as_str()) {
                    let sub_w = to_wide(&ext_sub);
                    let empty_w = to_wide("");
                    let mut hkey: HKEY = null_mut();
                    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, sub_w.as_ptr(), 0, KEY_WRITE, &mut hkey) } == ERROR_SUCCESS {
                        unsafe {
                            RegDeleteValueW(hkey, empty_w.as_ptr());
                            RegCloseKey(hkey);
                        }
                    }
                }
                let ow_sub = format!("Software\\Classes\\{dot_ext}\\OpenWithProgids");
                let ow_w = to_wide(&ow_sub);
                let pid_w = to_wide(&prog_id);
                let mut hkey: HKEY = null_mut();
                if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, ow_w.as_ptr(), 0, KEY_WRITE, &mut hkey) } == ERROR_SUCCESS {
                    unsafe {
                        RegDeleteValueW(hkey, pid_w.as_ptr());
                        RegCloseKey(hkey);
                    }
                }
            }
        }
        notify_shell();
        removed
    }
}

#[cfg(target_os = "macos")]
mod imp {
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
}

#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
mod imp {
    use super::AppEntry;
    pub fn register_all(_entries: &[AppEntry]) -> (usize, usize) { (0, 0) }
    pub fn ensure_registered_for_current_path(_entries: &[AppEntry]) -> bool { false }
    pub fn unregister_all(_entries: &[AppEntry]) -> usize { 0 }
}

pub use imp::{ensure_registered_for_current_path, register_all, unregister_all};
