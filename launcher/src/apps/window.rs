//! Win32 window integration: focusing, docking, overlay sync and viewport capture.
//! Every function has a no-op fallback on non-Windows targets.

#[allow(unused_imports)]
use super::*;

/// Brings the first visible top-level window owned by one of `pids` to the front.
#[cfg(windows)]
#[allow(unsafe_code, dead_code)]
pub fn focus_process(pids: &[u32]) -> bool {
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindow, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetForegroundWindow,
        ShowWindow, GW_OWNER, SW_RESTORE,
    };

    struct Ctx {
        pids: Vec<u32>,
        found: HWND,
    }

    unsafe extern "system" fn cb(hwnd: HWND, lp: LPARAM) -> BOOL {
        let ctx = &mut *(lp as *mut Ctx);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if ctx.pids.contains(&pid) && IsWindowVisible(hwnd) != 0 && GetWindow(hwnd, GW_OWNER).is_null() {
            ctx.found = hwnd;
            return 0;
        }
        1
    }

    let mut ctx = Ctx { pids: pids.to_vec(), found: std::ptr::null_mut() };
    unsafe {
        EnumWindows(Some(cb), &mut ctx as *mut Ctx as LPARAM);
        if ctx.found.is_null() {
            return false;
        }
        if IsIconic(ctx.found) != 0 {
            ShowWindow(ctx.found, SW_RESTORE);
        }
        SetForegroundWindow(ctx.found) != 0
    }
}

#[cfg(not(windows))]
#[allow(dead_code)]
pub fn focus_process(_pids: &[u32]) -> bool {
    false
}

/// True when an executable file stem belongs to the Craft app named `app_name`
/// (e.g. "PhotoCraft" matches `photocraft`, `PhotoCraft-desktop`; "HopCraft" matches `HOP`,
/// `hop-desktop`; "Craft Anything" matches `craft-anything`). CLI / helper binaries never match.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn exe_stem_matches_app(stem: &str, app_name: &str) -> bool {
    let norm = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let stem = norm(stem);
    let name = norm(app_name);
    if name.is_empty() {
        return false;
    }
    let is = |base: &str| !base.is_empty() && (stem == base || stem == format!("{base}desktop"));
    if is(&name) {
        return true;
    }
    // Apps whose binary is not named after the app. Kept explicit: dropping "Craft" in general
    // would let generic binaries such as `photo.exe` or `film.exe` pass for Craft apps.
    const BINARY_ALIASES: &[(&str, &str)] = &[("hopcraft", "hop")];
    BINARY_ALIASES.iter().any(|(app, bin)| name == *app && is(bin))
}

/// File stem of the executable running as `pid`, if it can be queried.
#[cfg(windows)]
#[allow(unsafe_code)]
#[cfg_attr(not(windows), allow(dead_code))]
pub fn process_exe_stem(pid: u32) -> Option<String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) != 0;
        CloseHandle(h);
        if !ok {
            return None;
        }
        let path = PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]));
        path.file_stem().map(|s| s.to_string_lossy().into_owned())
    }
}

#[cfg(not(windows))]
#[cfg_attr(not(windows), allow(dead_code))]
pub fn process_exe_stem(_pid: u32) -> Option<String> {
    None
}

/// True when process `pid` runs the executable of the Craft app named `app_name`.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn process_matches_app(pid: u32, app_name: &str) -> bool {
    process_exe_stem(pid).is_some_and(|stem| exe_stem_matches_app(&stem, app_name))
}

/// Returns (HWND as isize, [left, top, right, bottom]) client area rect in screen coordinates.
/// Matches windows of processes the launcher started (`pids`) or of the app's own executable.
#[cfg(windows)]
#[allow(unsafe_code)]
#[cfg_attr(not(windows), allow(dead_code))]
pub fn get_app_window_info(pids: &[u32], app_name: &str) -> Option<(isize, [f32; 4])> {
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClientRect, GetWindow, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
        IsWindowVisible, GW_OWNER,
    };

    struct Ctx {
        pids: Vec<u32>,
        name: String,
        by_process: HashMap<u32, bool>,
        best_area: i64,
        found_hwnd: HWND,
        rect: Option<[f32; 4]>,
    }

    unsafe extern "system" fn cb(hwnd: HWND, lp: LPARAM) -> BOOL {
        let ctx = &mut *(lp as *mut Ctx);
        if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
            return 1;
        }

        // Only top-level un-owned windows
        if !GetWindow(hwnd, GW_OWNER).is_null() {
            return 1;
        }

        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == std::process::id() {
            return 1;
        }

        // A window belongs to the app if its process is one we launched, or if the process
        // executable is the app's own binary (e.g. started outside the launcher). Window titles
        // are not used: words like "photo" or "word" also appear in browser tabs and documents,
        // which made the assistant dock onto (and resize) unrelated windows.
        let matched = ctx.pids.contains(&pid)
            || *ctx.by_process.entry(pid).or_insert_with(|| process_matches_app(pid, &ctx.name));
        if !matched {
            return 1;
        }

        // Skip assistant/toolbar overlays the app itself may own.
        let mut buf = [0u16; 512];
        let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        let lower_title = if len > 0 { String::from_utf16_lossy(&buf[..len as usize]).to_lowercase() } else { String::new() };
        if lower_title.ends_with(" ai")
            || lower_title.ends_with(" assistant")
            || lower_title.ends_with(" toolbar")
        {
            return 1;
        }

        if matched {
            let mut client_rc: RECT = std::mem::zeroed();
            if GetClientRect(hwnd, &mut client_rc) != 0 {
                let raw_w = client_rc.right - client_rc.left;
                let raw_h = client_rc.bottom - client_rc.top;
                // Only consider substantial application windows (exclude tooltips/assistants)
                if raw_w >= 300 && raw_h >= 200 {
                    let area = (raw_w as i64) * (raw_h as i64);
                    if area > ctx.best_area {
                        ctx.best_area = area;
                        ctx.found_hwnd = hwnd;
                        let mut pt = POINT { x: 0, y: 0 };
                        ClientToScreen(hwnd, &mut pt);
                        let left = pt.x as f32;
                        let top = pt.y as f32;
                        let right = (pt.x + raw_w) as f32;
                        let bottom = (pt.y + raw_h) as f32;
                        ctx.rect = Some([left, top, right, bottom]);
                    }
                }
            }
        }
        1
    }

    let mut ctx = Ctx {
        pids: pids.to_vec(),
        name: app_name.to_string(),
        by_process: HashMap::new(),
        best_area: 0,
        found_hwnd: std::ptr::null_mut(),
        rect: None,
    };
    unsafe {
        EnumWindows(Some(cb), &mut ctx as *mut Ctx as LPARAM);
    }
    if !ctx.found_hwnd.is_null() && ctx.rect.is_some() {
        Some((ctx.found_hwnd as isize, ctx.rect.unwrap()))
    } else {
        None
    }
}

/// Returns the [left, top, right, bottom] screen rect of a running app window's client area.
#[allow(dead_code)]
#[cfg(windows)]
pub fn get_app_window_rect(pids: &[u32], app_name: &str) -> Option<[f32; 4]> {
    get_app_window_info(pids, app_name).map(|(_, r)| r)
}

#[cfg(not(windows))]
#[cfg_attr(not(windows), allow(dead_code))]
pub fn get_app_window_info(_pids: &[u32], _app_name: &str) -> Option<(isize, [f32; 4])> {
    None
}

#[allow(dead_code)]
#[cfg(not(windows))]
pub fn get_app_window_rect(_pids: &[u32], _app_name: &str) -> Option<[f32; 4]> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exe_stem_matching() {
        assert!(exe_stem_matches_app("photocraft", "PhotoCraft"));
        assert!(exe_stem_matches_app("PhotoCraft-desktop", "PhotoCraft"));
        assert!(exe_stem_matches_app("HOP", "HopCraft"));
        assert!(exe_stem_matches_app("hop-desktop", "HopCraft"));
        assert!(exe_stem_matches_app("craft-anything", "Craft Anything"));
        // Helpers, other apps and look-alike names never match.
        assert!(!exe_stem_matches_app("photocraft-cli", "PhotoCraft"));
        assert!(!exe_stem_matches_app("chrome", "PhotoCraft"));
        assert!(!exe_stem_matches_app("WINWORD", "WordCraft"));
        assert!(!exe_stem_matches_app("photo", "PhotoCraft"), "generic binaries must not pass for Craft apps");
        assert!(!exe_stem_matches_app("film", "FilmCraft"));
        assert!(!exe_stem_matches_app("notepad", "PhotoCraft"));
        assert!(!exe_stem_matches_app("anything", ""));
    }

    /// Live check (Windows): prints which window each app resolves to. With a Notepad window
    /// titled e.g. "photo_layer.png.txt" open and VectorCraft running, PhotoCraft must be None
    /// and VectorCraft must be found:
    /// `cargo test --release live_window_matching -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_window_matching() {
        for name in ["PhotoCraft", "VectorCraft", "LightCraft", "WordCraft"] {
            println!("{name}: {:?}", get_app_window_info(&[], name));
        }
    }
}
