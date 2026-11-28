//! Per-user Windows file-association registration (`HKCU\Software\Classes`).
//! Ensures double-clicking Craft extensions works automatically on any PC
//! without requiring admin rights or hijacking existing system defaults.

use crate::apps::AppEntry;

#[cfg(target_os = "windows")]
mod imp {
    use super::AppEntry;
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

    const SKIP_COMPLETELY: &[&str] = &["exe", "bin"];
    const OPEN_WITH_ONLY: &[&str] = &[
        "png", "jpg", "jpeg", "webp", "tif", "tiff", "bmp", "gif",
        "mp4", "mov", "mkv", "avi", "webm", "m4v",
        "wav", "mp3", "flac", "ogg", "aif", "aiff",
        "txt", "md", "pdf", "hwp", "hwpx", "stl", "step", "stp", "obj", "xmp",
    ];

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

    fn extensions_for(app: &AppEntry) -> Vec<String> {
        let mut exts = app.meta.extensions.clone();
        if app.meta.id == "solidcraft" && !exts.iter().any(|x| x.eq_ignore_ascii_case("sc")) {
            exts.push("sc".to_string());
        }
        exts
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

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::AppEntry;
    pub fn register_all(_entries: &[AppEntry]) -> (usize, usize) { (0, 0) }
    pub fn ensure_registered_for_current_path(_entries: &[AppEntry]) -> bool { false }
    pub fn unregister_all(_entries: &[AppEntry]) -> usize { 0 }
}

pub use imp::{ensure_registered_for_current_path, register_all, unregister_all};
