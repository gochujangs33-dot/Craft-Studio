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
pub fn focus_process(_pids: &[u32]) -> bool {
    false
}

/// Posts a WM_DROPFILES message to target HWND so the file is loaded into the existing window
#[cfg(windows)]
#[allow(unsafe_code, dead_code)]
pub fn post_file_drop_to_window(hwnd: isize, file_path: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{HWND, WPARAM};
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GHND};
    use windows_sys::Win32::UI::Shell::DROPFILES;
    use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, SetForegroundWindow, WM_DROPFILES};

    let canonical = file_path.canonicalize().unwrap_or_else(|_| file_path.to_path_buf());
    let mut path_wide: Vec<u16> = canonical.as_os_str().encode_wide().collect();
    // Drop files string list is double-null terminated
    path_wide.push(0);
    path_wide.push(0);

    let dropfiles_size = std::mem::size_of::<DROPFILES>();
    let total_size = dropfiles_size + path_wide.len() * 2;

    unsafe {
        let target_hwnd = hwnd as HWND;
        let hglobal = GlobalAlloc(GHND, total_size);
        if hglobal.is_null() {
            return false;
        }
        let ptr = GlobalLock(hglobal) as *mut u8;
        if ptr.is_null() {
            return false;
        }

        let df = ptr as *mut DROPFILES;
        (*df).pFiles = dropfiles_size as u32;
        (*df).pt.x = 200;
        (*df).pt.y = 200;
        (*df).fNC = 0;
        (*df).fWide = 1;

        let dest_ptr = ptr.add(dropfiles_size) as *mut u16;
        std::ptr::copy_nonoverlapping(path_wide.as_ptr(), dest_ptr, path_wide.len());

        GlobalUnlock(hglobal);

        SetForegroundWindow(target_hwnd);
        let res = PostMessageW(target_hwnd, WM_DROPFILES, hglobal as WPARAM, 0);
        res != 0
    }
}

#[cfg(not(windows))]
pub fn post_file_drop_to_window(_hwnd: isize, _file_path: &Path) -> bool {
    false
}

/// Tries to apply/open a file in an already running app instance instead of spawning a new process
pub fn open_file_in_running_app(app_id: &str, file_path: &Path, _pids: &[u32], _app_name: &str) -> bool {
    // 1. PhotoCraft live reload RPC if applicable
    if app_id.eq_ignore_ascii_case("photocraft") {
        if crate::companion::photocraft_live_reload_document(file_path) {
            return true;
        }
    }

    // 2. Control RPC open command
    if crate::companion::live_open_via_rpc(app_id, file_path) {
        #[cfg(windows)]
        if let Some((hwnd, _)) = get_app_window_info(_pids, _app_name) {
            unsafe {
                use windows_sys::Win32::UI::WindowsAndMessaging::{
                    IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE,
                };
                if IsIconic(hwnd as _) != 0 {
                    ShowWindow(hwnd as _, SW_RESTORE);
                }
                SetForegroundWindow(hwnd as _);
            }
        }
        return true;
    }

    // 3. Win32 Window message drop + activate existing window
    #[cfg(windows)]
    if let Some((hwnd, _)) = get_app_window_info(_pids, _app_name) {
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE,
            };
            if IsIconic(hwnd as _) != 0 {
                ShowWindow(hwnd as _, SW_RESTORE);
            }
            SetForegroundWindow(hwnd as _);
        }

        // Post WM_DROPFILES so application loads the file seamlessly
        post_file_drop_to_window(hwnd, file_path);

        // Copy file path to clipboard as immediate fallback
        crate::companion::CompanionState::copy_text_to_clipboard(&file_path.to_string_lossy());
        return true;
    }

    false
}

/// True when an executable file stem belongs to the Craft app named `app_name`
/// (e.g. "PhotoCraft" matches `photocraft`, `PhotoCraft-desktop`; "HopCraft" matches `HOP`,
/// `hop-desktop`; "Craft Anything" matches `craft-anything`). CLI / helper binaries never match.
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
pub fn process_exe_stem(_pid: u32) -> Option<String> {
    None
}

/// True when process `pid` runs the executable of the Craft app named `app_name`.
pub fn process_matches_app(pid: u32, app_name: &str) -> bool {
    process_exe_stem(pid).is_some_and(|stem| exe_stem_matches_app(&stem, app_name))
}

/// Returns (HWND as isize, [left, top, right, bottom]) client area rect in screen coordinates.
/// Matches windows of processes the launcher started (`pids`) or of the app's own executable.
#[cfg(windows)]
#[allow(unsafe_code)]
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
            || lower_title.contains("ai 도우미")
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
pub fn get_app_window_info(_pids: &[u32], _app_name: &str) -> Option<(isize, [f32; 4])> {
    None
}

#[allow(dead_code)]
#[cfg(not(windows))]
pub fn get_app_window_rect(_pids: &[u32], _app_name: &str) -> Option<[f32; 4]> {
    None
}

/// Checks if the target app window or companion is currently the foreground window
#[allow(dead_code)]
#[cfg(windows)]
pub fn is_app_or_companion_foreground(target_hwnd: isize, companion_title: &str, pids: &[u32]) -> bool {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetAncestor, GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId,
        GA_ROOT, GA_ROOTOWNER,
    };
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() {
            return false;
        }
        let target = target_hwnd as HWND;
        if fg == target || GetAncestor(fg, GA_ROOT) == target || GetAncestor(fg, GA_ROOTOWNER) == target {
            return true;
        }

        let mut fg_pid = 0u32;
        GetWindowThreadProcessId(fg, &mut fg_pid);

        // Match against target_hwnd's own process ID directly
        let mut target_pid = 0u32;
        GetWindowThreadProcessId(target, &mut target_pid);
        if target_pid != 0 && fg_pid == target_pid {
            return true;
        }

        // Match against known child PIDs from runner
        if !pids.is_empty() && pids.contains(&fg_pid) {
            return true;
        }

        // If launcher itself is foreground (e.g. while launching or interacting), keep active
        if fg_pid == std::process::id() {
            return true;
        }

        let mut buf = [0u16; 256];
        let len = GetWindowTextW(fg, buf.as_mut_ptr(), buf.len() as i32);
        if len > 0 {
            let title = String::from_utf16_lossy(&buf[..len as usize]);
            if title == companion_title || title.contains("AI 도우미") {
                return true;
            }
        }
        false
    }
}

#[allow(dead_code)]
#[cfg(not(windows))]
pub fn is_app_or_companion_foreground(_target_hwnd: isize, _companion_title: &str, _pids: &[u32]) -> bool {
    true
}

/// Checks if the given window is minimized (iconic)
#[cfg(windows)]
pub fn is_window_iconic(hwnd_val: isize) -> bool {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::IsIconic;
    unsafe {
        if hwnd_val == 0 {
            return true;
        }
        IsIconic(hwnd_val as HWND) != 0
    }
}

#[cfg(not(windows))]
pub fn is_window_iconic(_hwnd_val: isize) -> bool {
    false
}

/// Links the companion window to the target app as an owned window (GWLP_HWNDPARENT)
#[allow(dead_code)]
#[cfg(windows)]
pub fn set_companion_owner(companion_title: &str, target_hwnd_val: isize) {
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowLongPtrW, GetWindowTextW, GetWindowThreadProcessId, SetWindowLongPtrW,
        SetWindowPos, ShowWindow, GWLP_HWNDPARENT, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOSIZE, SWP_SHOWWINDOW, SW_SHOWNOACTIVATE,
    };

    struct FindCtx {
        title: String,
        self_pid: u32,
        found: HWND,
    }

    unsafe extern "system" fn enum_cb(hwnd: HWND, lp: LPARAM) -> BOOL {
        let ctx = &mut *(lp as *mut FindCtx);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid != ctx.self_pid {
            return 1;
        }
        let mut buf = [0u16; 256];
        let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if len > 0 {
            let title = String::from_utf16_lossy(&buf[..len as usize]);
            if title == ctx.title || title.starts_with(&ctx.title) {
                ctx.found = hwnd;
                return 0; // stop
            }
        }
        1
    }

    let mut ctx = FindCtx {
        title: companion_title.to_string(),
        self_pid: std::process::id(),
        found: std::ptr::null_mut(),
    };
    unsafe {
        EnumWindows(Some(enum_cb), &mut ctx as *mut FindCtx as LPARAM);
        if !ctx.found.is_null() && target_hwnd_val != 0 {
            let target_hwnd = target_hwnd_val as HWND;
            let current = GetWindowLongPtrW(ctx.found, GWLP_HWNDPARENT);
            if current != target_hwnd as isize {
                SetWindowLongPtrW(ctx.found, GWLP_HWNDPARENT, target_hwnd as isize);
                SetWindowPos(
                    ctx.found,
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
                );
            }
            ShowWindow(ctx.found, SW_SHOWNOACTIVATE);
        }
    }
}

#[cfg(not(windows))]
pub fn set_companion_owner(_companion_title: &str, _target_hwnd_val: isize) {}

/// Finds one of the launcher's own top-level windows (a companion viewport) by exact title.
///
/// Called several times per frame while an assistant is docked, so results are cached: a cached
/// handle is reused while it is still a window of ours with the same title, and a miss is
/// remembered for a second (the toolbar viewport, for example, never exists). This replaces a
/// full `EnumWindows` walk of every desktop window on each call.
#[cfg(windows)]
#[allow(unsafe_code)]
fn find_own_window_cached(title: &str) -> isize {
    use std::cell::RefCell;
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsWindow,
    };

    const MISS_TTL: Duration = Duration::from_secs(1);

    thread_local! {
        static CACHE: RefCell<HashMap<String, (isize, Instant)>> = RefCell::new(HashMap::new());
    }

    unsafe fn title_of(hwnd: HWND) -> Option<String> {
        let mut buf = [0u16; 256];
        let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        (len > 0).then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }

    unsafe fn is_our_window(hwnd: HWND, title: &str) -> bool {
        let mut pid = 0u32;
        IsWindow(hwnd) != 0
            && GetWindowThreadProcessId(hwnd, &mut pid) != 0
            && pid == std::process::id()
            && title_of(hwnd).as_deref() == Some(title)
    }

    let cached = CACHE.with(|c| c.borrow().get(title).copied());
    if let Some((hwnd, at)) = cached {
        if hwnd != 0 && unsafe { is_our_window(hwnd as HWND, title) } {
            return hwnd;
        }
        if hwnd == 0 && at.elapsed() < MISS_TTL {
            return 0;
        }
    }

    struct FindCtx<'a> {
        title: &'a str,
        self_pid: u32,
        found: HWND,
    }

    unsafe extern "system" fn enum_cb(hwnd: HWND, lp: LPARAM) -> BOOL {
        let ctx = &mut *(lp as *mut FindCtx);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == ctx.self_pid && title_of(hwnd).as_deref() == Some(ctx.title) {
            ctx.found = hwnd;
            return 0;
        }
        1
    }

    let mut ctx = FindCtx { title, self_pid: std::process::id(), found: std::ptr::null_mut() };
    unsafe {
        EnumWindows(Some(enum_cb), &mut ctx as *mut FindCtx as LPARAM);
    }
    let found = ctx.found as isize;
    CACHE.with(|c| c.borrow_mut().insert(title.to_string(), (found, Instant::now())));
    found
}

/// Synchronizes the exact Win32 position, size, owner, and visibility of a companion/toolbar viewport
#[cfg(windows)]
pub fn sync_companion_window(
    companion_title: &str,
    target_hwnd_val: isize,
    visible: bool,
    x_px: i32,
    y_px: i32,
    w_px: i32,
    h_px: i32,
) {
    use windows_sys::Win32::Foundation::{HWND, RECT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, GetWindowRect,
        IsWindowVisible, SetWindowLongPtrW, SetWindowPos, ShowWindow, GWLP_HWNDPARENT,
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE,
    };

    struct FindCtx {
        found: HWND,
    }
    let ctx = FindCtx { found: find_own_window_cached(companion_title) as HWND };

    unsafe {
        if ctx.found.is_null() {
            return;
        }

        if target_hwnd_val != 0 {
            let target_hwnd = target_hwnd_val as HWND;
            let current = GetWindowLongPtrW(ctx.found, GWLP_HWNDPARENT);
            if current != target_hwnd as isize {
                SetWindowLongPtrW(ctx.found, GWLP_HWNDPARENT, target_hwnd as isize);
            }
        }

        if !visible {
            if IsWindowVisible(ctx.found) != 0 {
                ShowWindow(ctx.found, SW_HIDE);
            }
            return;
        }

        if IsWindowVisible(ctx.found) == 0 {
            ShowWindow(ctx.found, SW_SHOWNOACTIVATE);
        }

        let mut rc: RECT = std::mem::zeroed();
        let need_move = if GetWindowRect(ctx.found, &mut rc) != 0 {
            (rc.left - x_px).abs() > 1
                || (rc.top - y_px).abs() > 1
                || ((rc.right - rc.left) - w_px).abs() > 1
                || ((rc.bottom - rc.top) - h_px).abs() > 1
        } else {
            true
        };

        if need_move {
            SetWindowPos(
                ctx.found,
                std::ptr::null_mut(),
                x_px,
                y_px,
                w_px.max(1),
                h_px.max(1),
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
            );
        }
    }
}

#[cfg(not(windows))]
pub fn sync_companion_window(
    _companion_title: &str,
    _target_hwnd_val: isize,
    _visible: bool,
    _x_px: i32,
    _y_px: i32,
    _w_px: i32,
    _h_px: i32,
) {
}

/// Resizes the target application window side-by-side when the Assistant panel is open so that
/// the Assistant docks cleanly on the far right without covering the app's native right sidebar
/// (e.g. PhotoCraft's Color / Properties / Layers panels). Restores the window when Assistant closes.
/// Returns `(app_client_rect_px, dock_screen_rect_px)`.
#[cfg(windows)]
pub fn apply_window_split_dock(
    target_hwnd_val: isize,
    dock_w_px: i32,
    want_split: bool,
    fallback_rect: [f32; 4],
) -> ([f32; 4], [f32; 4]) {
    use std::sync::{Mutex, OnceLock};
    use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        ClientToScreen, GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetClientRect, GetWindowRect, IsIconic, IsWindowVisible, IsZoomed, SetWindowPos, ShowWindow,
        SWP_NOACTIVATE, SWP_NOZORDER, SW_MAXIMIZE, SW_RESTORE,
    };

    #[derive(Clone, Copy)]
    struct SplitWinState {
        is_split: bool,
        was_maximized: bool,
        orig_rect: [i32; 4],
    }

    static SPLIT_MAP: OnceLock<Mutex<HashMap<isize, SplitWinState>>> = OnceLock::new();
    let map_mutex = SPLIT_MAP.get_or_init(|| Mutex::new(HashMap::new()));

    if target_hwnd_val == 0 {
        let r = fallback_rect;
        return (r, [r[2] - dock_w_px as f32, r[1], r[2], r[3]]);
    }

    let hwnd = target_hwnd_val as HWND;
    unsafe {
        if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
            let r = fallback_rect;
            return (r, [r[2] - dock_w_px as f32, r[1], r[2], r[3]]);
        }

        // Query monitor work area
        let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        let work_rc = if !hmon.is_null() && GetMonitorInfoW(hmon, &mut mi) != 0 {
            mi.rcWork
        } else {
            RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040,
            }
        };

        let mut win_rc: RECT = std::mem::zeroed();
        GetWindowRect(hwnd, &mut win_rc);

        let mut map = map_mutex.lock().unwrap();

        if want_split {
            let entry = map.entry(target_hwnd_val).or_insert(SplitWinState {
                is_split: false,
                was_maximized: IsZoomed(hwnd) != 0,
                orig_rect: [win_rc.left, win_rc.top, win_rc.right, win_rc.bottom],
            });

            if !entry.is_split {
                entry.was_maximized = IsZoomed(hwnd) != 0;
                entry.orig_rect = [win_rc.left, win_rc.top, win_rc.right, win_rc.bottom];
                entry.is_split = true;
            }

            if IsZoomed(hwnd) != 0 {
                entry.was_maximized = true;
                ShowWindow(hwnd, SW_RESTORE);
                GetWindowRect(hwnd, &mut win_rc);
            }

            let mut cli_rc: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut cli_rc);
            let mut pt = POINT { x: 0, y: 0 };
            ClientToScreen(hwnd, &mut pt);
            let cli_left = pt.x;
            let _cli_top = pt.y;
            let cli_right = pt.x + (cli_rc.right - cli_rc.left);
            let cli_bottom = pt.y + (cli_rc.bottom - cli_rc.top);

            let pad_left = (cli_left - win_rc.left).max(0);
            let pad_right = (win_rc.right - cli_right).max(0);
            let pad_bottom = (win_rc.bottom - cli_bottom).max(0);

            let max_app_right = work_rc.right - dock_w_px;
            if entry.was_maximized || cli_right > max_app_right {
                let target_left = if entry.was_maximized {
                    work_rc.left
                } else {
                    cli_left.min(max_app_right - 500).max(work_rc.left)
                };
                let target_top = if entry.was_maximized {
                    work_rc.top
                } else {
                    win_rc.top.max(work_rc.top)
                };
                let target_right = max_app_right;
                let target_bottom = if entry.was_maximized {
                    work_rc.bottom
                } else {
                    cli_bottom.min(work_rc.bottom)
                };

                let new_win_x = target_left - pad_left;
                let new_win_y = target_top;
                let new_win_w = (target_right - target_left) + pad_left + pad_right;
                let new_win_h = (target_bottom - target_top) + pad_bottom;

                if (win_rc.left - new_win_x).abs() > 2
                    || (win_rc.top - new_win_y).abs() > 2
                    || ((win_rc.right - win_rc.left) - new_win_w).abs() > 2
                    || ((win_rc.bottom - win_rc.top) - new_win_h).abs() > 2
                {
                    SetWindowPos(
                        hwnd,
                        std::ptr::null_mut(),
                        new_win_x,
                        new_win_y,
                        new_win_w,
                        new_win_h,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
            }

            // Re-query updated client rect after potential resize
            GetWindowRect(hwnd, &mut win_rc);
            GetClientRect(hwnd, &mut cli_rc);
            let mut pt2 = POINT { x: 0, y: 0 };
            ClientToScreen(hwnd, &mut pt2);
            let c_left = pt2.x as f32;
            let c_top = pt2.y as f32;
            let c_right = (pt2.x + (cli_rc.right - cli_rc.left)) as f32;
            let c_bottom = (pt2.y + (cli_rc.bottom - cli_rc.top)) as f32;

            let dock_left = c_right;
            let dock_top = if entry.was_maximized {
                work_rc.top as f32
            } else {
                c_top
            };
            let dock_right = c_right + (dock_w_px as f32);
            let dock_bottom = if entry.was_maximized {
                work_rc.bottom as f32
            } else {
                c_bottom
            };

            ([c_left, c_top, c_right, c_bottom], [dock_left, dock_top, dock_right, dock_bottom])
        } else {
            if let Some(entry) = map.get_mut(&target_hwnd_val) {
                if entry.is_split {
                    entry.is_split = false;
                    if entry.was_maximized {
                        ShowWindow(hwnd, SW_MAXIMIZE);
                    } else {
                        let [ox, oy, or, ob] = entry.orig_rect;
                        SetWindowPos(
                            hwnd,
                            std::ptr::null_mut(),
                            ox,
                            oy,
                            (or - ox).max(400),
                            (ob - oy).max(300),
                            SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                    }
                }
            }

            let mut cli_rc: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut cli_rc);
            let mut pt = POINT { x: 0, y: 0 };
            ClientToScreen(hwnd, &mut pt);
            let c_left = pt.x as f32;
            let c_top = pt.y as f32;
            let c_right = (pt.x + (cli_rc.right - cli_rc.left)) as f32;
            let c_bottom = (pt.y + (cli_rc.bottom - cli_rc.top)) as f32;

            ([c_left, c_top, c_right, c_bottom], [-15000.0, -15000.0, -14680.0, -14800.0])
        }
    }
}

#[cfg(not(windows))]
pub fn apply_window_split_dock(
    _target_hwnd_val: isize,
    dock_w_px: i32,
    _want_split: bool,
    fallback_rect: [f32; 4],
) -> ([f32; 4], [f32; 4]) {
    let r = fallback_rect;
    (r, [r[2] - dock_w_px as f32, r[1], r[2], r[3]])
}

/// Captures the target window (PrintWindow, so overlapping windows are not included) and measures the
/// width in physical pixels of its native right-hand sidebar. Returns `Some(0)` when no sidebar is found.
/// The sidebar's left edge is the left-most full-height vertical colour edge in the right part of the window.
#[cfg(windows)]
#[allow(unsafe_code)]
#[allow(dead_code)]
pub fn detect_native_sidebar_width(target_hwnd_val: isize) -> Option<f32> {
    use windows_sys::Win32::Foundation::{HWND, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC,
        SelectObject, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS,
    };
    use windows_sys::Win32::Storage::Xps::PrintWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect;

    if target_hwnd_val == 0 {
        return None;
    }
    let hwnd = target_hwnd_val as HWND;
    unsafe {
        let mut rc: RECT = std::mem::zeroed();
        if GetClientRect(hwnd, &mut rc) == 0 {
            return None;
        }
        let w = (rc.right - rc.left).max(0) as usize;
        let h = (rc.bottom - rc.top).max(0) as usize;
        if w < 600 || h < 300 {
            return None;
        }

        let screen = GetDC(std::ptr::null_mut());
        if screen.is_null() {
            return None;
        }
        let mem = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, w as i32, h as i32);
        if mem.is_null() || bmp.is_null() {
            if !bmp.is_null() {
                DeleteObject(bmp);
            }
            if !mem.is_null() {
                DeleteDC(mem);
            }
            ReleaseDC(std::ptr::null_mut(), screen);
            return None;
        }
        let old = SelectObject(mem, bmp);
        // PW_CLIENTONLY (1) | PW_RENDERFULLCONTENT (2)
        let printed = PrintWindow(hwnd, mem, 3) != 0;

        let mut buf = vec![0u8; w * h * 4];
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: -(h as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: 0,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        };
        let got = GetDIBits(mem, bmp, 0, h as u32, buf.as_mut_ptr() as *mut _, &mut bmi, DIB_RGB_COLORS);

        SelectObject(mem, old);
        DeleteObject(bmp);
        DeleteDC(mem);
        ReleaseDC(std::ptr::null_mut(), screen);

        if !printed || got == 0 {
            return None;
        }

        let px = |x: usize, y: usize| -> [i32; 3] {
            let i = (y * w + x) * 4;
            [buf[i] as i32, buf[i + 1] as i32, buf[i + 2] as i32]
        };

        // Rows between the ribbon and the status bar
        let rows = 48usize;
        let y0 = h * 25 / 100;
        let y1 = h * 85 / 100;
        let ys: Vec<usize> = (0..rows).map(|k| y0 + (y1 - y0) * k / (rows - 1)).collect();

        // The sidebar is between 200px and 560px wide
        let x_min = w.saturating_sub(560).max(8);
        let x_max = w.saturating_sub(200);
        for x in x_min..x_max {
            let mut hits = 0usize;
            for &y in &ys {
                let a = px(x, y);
                let b = px(x - 3, y);
                let d = (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs();
                if d > 30 {
                    hits += 1;
                }
            }
            if hits * 100 >= rows * 88 {
                return Some((w - x) as f32);
            }
        }
        Some(0.0)
    }
}

/// Returns the standard native right-hand sidebar width in logical points for each Craft application.
/// When AI Companion is open, it docks directly to the left of this sidebar so the app's native
/// properties/layers/inspector panels are never obscured.
#[allow(dead_code)]
pub fn default_sidebar_width_for_app(app_id: &str) -> f32 {
    match app_id.to_ascii_lowercase().as_str() {
        "cadcraft" => 300.0,
        "solidcraft" => 280.0,
        "photocraft" => 280.0,
        "deckcraft" => 300.0,
        "figcraft" => 280.0,
        "filmcraft" => 300.0,
        "vectorcraft" => 280.0,
        "designcraft" => 280.0,
        "lightcraft" => 320.0,
        "wordcraft" => 260.0,
        "gridcraft" => 260.0,
        "soundcraft" => 260.0,
        "pdfcraft" => 260.0,
        "effectcraft" => 280.0,
        "hop" => 260.0,
        _ => 280.0,
    }
}

#[cfg(not(windows))]
#[allow(dead_code)]
pub fn detect_native_sidebar_width(_target_hwnd_val: isize) -> Option<f32> {
    None
}

/// Detects if the target app has an open right-side panel (e.g. DeckCraft's Format Shape, PhotoCraft's right panel).
/// PhotoCraft always has a right panel.
/// DeckCraft is detected via Win32 GetPixel inspection near (right - 150, top + 140) and border at (right - 288).
#[cfg(windows)]
#[allow(dead_code)]
pub fn detect_side_menu_open(target_hwnd_val: isize, rect: [f32; 4], ppp: f32, app_id: &str) -> bool {
    let lower_id = app_id.to_lowercase();
    if lower_id == "photocraft" {
        return true;
    }
    if lower_id == "solidcraft" || lower_id == "cadcraft" {
        return false;
    }

    unsafe {
        use windows_sys::Win32::Foundation::HWND;
        use windows_sys::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC};

        let hwnd = if target_hwnd_val != 0 {
            target_hwnd_val as HWND
        } else {
            std::ptr::null_mut()
        };
        let hdc = GetDC(hwnd);
        if hdc.is_null() {
            return false;
        }

        // Relative client sampling coordinates
        let client_w = (rect[2] - rect[0]) as i32;
        let x_in = client_w - (150.0 * ppp) as i32;
        let x_out = client_w - (310.0 * ppp) as i32;
        let y_samples = [
            (140.0 * ppp) as i32,
            (200.0 * ppp) as i32,
            (260.0 * ppp) as i32,
        ];

        let mut diff_count = 0;
        for &y in &y_samples {
            let col_in = GetPixel(hdc, x_in, y);
            let col_out = GetPixel(hdc, x_out, y);
            if col_in != 0xFFFFFFFF && col_out != 0xFFFFFFFF {
                let r_in = (col_in & 0xFF) as i32;
                let g_in = ((col_in >> 8) & 0xFF) as i32;
                let b_in = ((col_in >> 16) & 0xFF) as i32;

                let r_out = (col_out & 0xFF) as i32;
                let g_out = ((col_out >> 8) & 0xFF) as i32;
                let b_out = ((col_out >> 16) & 0xFF) as i32;

                let dist = (r_in - r_out).abs() + (g_in - g_out).abs() + (b_in - b_out).abs();
                if dist > 20 {
                    diff_count += 1;
                }
            }
        }

        ReleaseDC(hwnd, hdc);
        diff_count >= 2
    }
}

#[cfg(not(windows))]
#[allow(dead_code)]
pub fn detect_side_menu_open(_target_hwnd_val: isize, _rect: [f32; 4], _ppp: f32, app_id: &str) -> bool {
    app_id.eq_ignore_ascii_case("photocraft")
}

/// Detects rising edge of Ctrl + Shift + A shortcut globally
#[cfg(windows)]
pub fn check_ctrl_shift_a_edge() -> bool {
    use std::sync::atomic::{AtomicBool, Ordering};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_SHIFT};
    static WAS_DOWN: AtomicBool = AtomicBool::new(false);
    unsafe {
        let ctrl = (GetAsyncKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0;
        let shift = (GetAsyncKeyState(VK_SHIFT as i32) as u16 & 0x8000) != 0;
        let a_key = (GetAsyncKeyState(0x41) as u16 & 0x8000) != 0;
        let is_down = ctrl && shift && a_key;
        let prev = WAS_DOWN.swap(is_down, Ordering::SeqCst);
        is_down && !prev
    }
}

#[cfg(not(windows))]
pub fn check_ctrl_shift_a_edge() -> bool {
    false
}

/// Checks if the foreground window specifically belongs to this target app or its Assistant/Toolbar viewport
#[cfg(windows)]
pub fn is_specific_app_foreground(target_hwnd: isize, app_name: &str, pids: &[u32]) -> bool {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetAncestor, GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId,
        GA_ROOT, GA_ROOTOWNER,
    };
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() {
            return false;
        }
        let target = target_hwnd as HWND;
        if fg == target || GetAncestor(fg, GA_ROOT) == target || GetAncestor(fg, GA_ROOTOWNER) == target {
            return true;
        }

        let mut fg_pid = 0u32;
        GetWindowThreadProcessId(fg, &mut fg_pid);

        let mut target_pid = 0u32;
        GetWindowThreadProcessId(target, &mut target_pid);
        if target_pid != 0 && fg_pid == target_pid {
            return true;
        }

        if !pids.is_empty() && pids.contains(&fg_pid) {
            return true;
        }

        let mut buf = [0u16; 256];
        let len = GetWindowTextW(fg, buf.as_mut_ptr(), buf.len() as i32);
        if len > 0 {
            let title = String::from_utf16_lossy(&buf[..len as usize]);
            let prefix1 = format!("{app_name} AI");
            let prefix2 = format!("{app_name} Assistant");
            let prefix3 = format!("{app_name} Toolbar");
            if title.starts_with(&prefix1) || title.starts_with(&prefix2) || title.starts_with(&prefix3) {
                return true;
            }
        }
        false
    }
}

#[cfg(not(windows))]
pub fn is_specific_app_foreground(_target_hwnd: isize, _app_name: &str, _pids: &[u32]) -> bool {
    true
}

/// Captures the target application's live client viewport into an RgbaImage (for Attach View feature)
#[cfg(windows)]
pub fn capture_app_viewport(target_hwnd_val: isize) -> Option<image::RgbaImage> {
    use windows_sys::Win32::Foundation::{HWND, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC,
        SelectObject, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS,
    };
    use windows_sys::Win32::Storage::Xps::PrintWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect;

    if target_hwnd_val == 0 {
        return None;
    }
    let hwnd = target_hwnd_val as HWND;
    unsafe {
        let mut rc: RECT = std::mem::zeroed();
        if GetClientRect(hwnd, &mut rc) == 0 {
            return None;
        }
        let w = (rc.right - rc.left).max(0) as usize;
        let h = (rc.bottom - rc.top).max(0) as usize;
        if w < 100 || h < 100 {
            return None;
        }

        let screen = GetDC(std::ptr::null_mut());
        if screen.is_null() {
            return None;
        }
        let mem = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, w as i32, h as i32);
        if mem.is_null() || bmp.is_null() {
            if !bmp.is_null() {
                DeleteObject(bmp);
            }
            if !mem.is_null() {
                DeleteDC(mem);
            }
            ReleaseDC(std::ptr::null_mut(), screen);
            return None;
        }
        let old = SelectObject(mem, bmp);
        let printed = PrintWindow(hwnd, mem, 3) != 0;

        let mut buf = vec![0u8; w * h * 4];
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: -(h as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: 0,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        };
        let got = GetDIBits(mem, bmp, 0, h as u32, buf.as_mut_ptr() as *mut _, &mut bmi, DIB_RGB_COLORS);

        SelectObject(mem, old);
        DeleteObject(bmp);
        DeleteDC(mem);
        ReleaseDC(std::ptr::null_mut(), screen);

        if !printed || got == 0 {
            return None;
        }

        // Convert BGRA to RGBA
        for px in buf.chunks_exact_mut(4) {
            px.swap(0, 2);
            px[3] = 255;
        }

        image::RgbaImage::from_raw(w as u32, h as u32, buf)
    }
}

#[cfg(not(windows))]
pub fn capture_app_viewport(_target_hwnd_val: isize) -> Option<image::RgbaImage> {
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
