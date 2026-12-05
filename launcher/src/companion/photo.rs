//! PhotoCraft helpers: active-file detection, background removal and spot healing.

#[allow(unused_imports)]
use super::*;

pub(super) fn find_photocraft_cli(saves_dir: &Path) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(parent) = saves_dir.parent() {
        candidates.push(parent.join("apps").join("photocraft").join("photocraft-cli.exe"));
        candidates.push(parent.join("apps").join("photocraft").join("photocraft-cli"));
        if let Some(grand) = parent.parent() {
            candidates.push(grand.join("apps").join("photocraft").join("photocraft-cli.exe"));
            candidates.push(grand.join("apps").join("photocraft").join("photocraft-cli"));
            candidates.push(grand.join("dist").join("apps").join("photocraft").join("photocraft-cli.exe"));
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.join("apps").join("photocraft").join("photocraft-cli.exe"));
            candidates.push(parent.join("apps").join("photocraft").join("photocraft-cli"));
            candidates.push(parent.join("dist").join("apps").join("photocraft").join("photocraft-cli.exe"));
        }
    }
    candidates.push(PathBuf::from("dist/apps/photocraft/photocraft-cli.exe"));
    candidates.push(PathBuf::from("apps/photocraft/photocraft-cli.exe"));

    candidates.into_iter().find(|p| p.is_file())
}

#[cfg(windows)]
pub(super) fn get_photocraft_window_active_filename() -> Option<String> {
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible};

    struct WindowFinder {
        found: Option<String>,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let finder = &mut *(lparam as *mut WindowFinder);
        if IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        // Only real PhotoCraft windows: a browser tab or document titled "PhotoCraft ..." must
        // not be mistaken for the editor.
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if !crate::apps::process_matches_app(pid, "PhotoCraft") {
            return 1;
        }
        let mut buf = [0u16; 512];
        let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if len > 0 {
            let title = String::from_utf16_lossy(&buf[..len as usize]);
            let lower = title.to_lowercase();
            if lower.contains("photocraft") {
                for sep in ['•', '·', '-'] {
                    if let Some(idx) = title.find(sep) {
                        let candidate = title[..idx].trim().trim_end_matches('*').trim();
                        let cand_lower = candidate.to_lowercase();
                        if cand_lower.ends_with(".png")
                            || cand_lower.ends_with(".jpg")
                            || cand_lower.ends_with(".jpeg")
                            || cand_lower.ends_with(".webp")
                            || cand_lower.ends_with(".psd")
                            || cand_lower.ends_with(".bmp")
                        {
                            finder.found = Some(candidate.to_string());
                            return 0; // stop
                        }
                    }
                }
            }
        }
        1
    }

    let mut finder = WindowFinder { found: None };
    unsafe {
        EnumWindows(Some(enum_proc), &mut finder as *mut WindowFinder as LPARAM);
    }
    finder.found
}

#[cfg(not(windows))]
pub(super) fn get_photocraft_window_active_filename() -> Option<String> {
    None
}

pub(super) fn find_file_in_user_locations(filename: &str, saves_dir: &Path) -> Option<PathBuf> {
    let mut candidates = Vec::new();

    if let Some(user_profile) = std::env::var_os("USERPROFILE") {
        let u = PathBuf::from(user_profile);
        candidates.push(u.join("Downloads").join(filename));
        candidates.push(u.join("Desktop").join(filename));
        candidates.push(u.join("Pictures").join(filename));
        candidates.push(u.join("Documents").join(filename));
    }
    #[cfg(target_os = "macos")]
    if let Some(home) = std::env::var_os("HOME") {
        let h = PathBuf::from(home);
        candidates.push(h.join("Downloads").join(filename));
        candidates.push(h.join("Desktop").join(filename));
        candidates.push(h.join("Pictures").join(filename));
    }

    candidates.push(saves_dir.join(filename));
    if let Some(parent) = saves_dir.parent() {
        candidates.push(parent.join(filename));
        candidates.push(parent.join("PhotoCraft").join(filename));
    }

    candidates.into_iter().find(|p| p.is_file())
}

pub(super) fn run_rembg_cutout(input: &Path, output: &Path) -> bool {
    let mut script_candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            script_candidates.push(parent.join("scripts").join("rembg_cutout.py"));
            script_candidates.push(parent.join("dist").join("scripts").join("rembg_cutout.py"));
            if let Some(grand) = parent.parent() {
                script_candidates.push(grand.join("scripts").join("rembg_cutout.py"));
                script_candidates.push(grand.join("dist").join("scripts").join("rembg_cutout.py"));
            }
        }
    }
    script_candidates.push(PathBuf::from("dist/scripts/rembg_cutout.py"));
    script_candidates.push(PathBuf::from("scripts/rembg_cutout.py"));

    let Some(script) = script_candidates.into_iter().find(|p| p.is_file()) else {
        return false;
    };

    for py in ["python", "py", "python3"] {
        #[cfg(windows)]
        let status = {
            use std::os::windows::process::CommandExt;
            std::process::Command::new(py)
                .args([script.to_string_lossy().as_ref(), input.to_string_lossy().as_ref(), output.to_string_lossy().as_ref()])
                .creation_flags(0x08000000)
                .status()
        };

        #[cfg(not(windows))]
        let status = std::process::Command::new(py)
            .args([script.to_string_lossy().as_ref(), input.to_string_lossy().as_ref(), output.to_string_lossy().as_ref()])
            .status();

        if let Ok(s) = status {
            if s.success() && output.is_file() {
                return true;
            }
        }
    }
    false
}

pub(super) fn detect_photocraft_active_file(saves_dir: &Path) -> Option<(PathBuf, String)> {
    // 1. Detect from active PhotoCraft window title
    if let Some(fname) = get_photocraft_window_active_filename() {
        if let Some(found_path) = find_file_in_user_locations(&fname, saves_dir) {
            return Some((found_path, fname));
        }
    }

    // 2. Check PhotoCraftData preferences.json
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.join("apps").join("photocraft").join("PhotoCraftData").join("preferences.json"));
            candidates.push(parent.join("dist").join("apps").join("photocraft").join("PhotoCraftData").join("preferences.json"));
        }
    }
    candidates.push(PathBuf::from("dist/apps/photocraft/PhotoCraftData/preferences.json"));
    candidates.push(PathBuf::from("apps/photocraft/PhotoCraftData/preferences.json"));

    for p in candidates {
        if let Ok(content) = std::fs::read_to_string(&p) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&content) {
                if let Some(recent) = val.get("fileHandling").and_then(|f| f.get("recentFiles")).and_then(|r| r.as_array()) {
                    if let Some(first) = recent.first().and_then(|s| s.as_str()) {
                        let path = PathBuf::from(first);
                        if path.is_file() {
                            let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                            return Some((path, name));
                        }
                    }
                }
            }
        }
    }

    // 3. Check recently downloaded images in Downloads directory
    if let Some(user_profile) = std::env::var_os("USERPROFILE") {
        let dl = PathBuf::from(user_profile).join("Downloads");
        if dl.is_dir() {
            if let Ok(rd) = std::fs::read_dir(&dl) {
                let mut list: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| {
                    p.is_file() && p.extension().is_some_and(|e| matches!(e.to_str().unwrap_or_default().to_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp"))
                }).collect();
                list.sort_by_key(|p| p.metadata().and_then(|m| m.modified()).ok());
                if let Some(last) = list.last() {
                    if let Ok(m) = last.metadata().and_then(|m| m.modified()) {
                        if let Ok(elapsed) = m.elapsed() {
                            if elapsed.as_secs() < 3 * 3600 {
                                let name = last.file_name().unwrap_or_default().to_string_lossy().to_string();
                                return Some((last.clone(), name));
                            }
                        }
                    }
                }
            }
        }
    }

    // 4. Check saves_dir
    if saves_dir.is_dir() {
        if let Ok(rd) = std::fs::read_dir(saves_dir) {
            let mut list: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| {
                p.is_file() && p.extension().is_some_and(|e| matches!(e.to_str().unwrap_or_default().to_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp"))
            }).collect();
            list.sort_by_key(|p| p.metadata().and_then(|m| m.modified()).ok());
            if let Some(last) = list.last() {
                let name = last.file_name().unwrap_or_default().to_string_lossy().to_string();
                return Some((last.clone(), name));
            }
        }
    }
    None
}

pub(super) fn heal_spot_at(img: &mut image::RgbaImage, cx: u32, cy: u32, radius: u32) {
    let w = img.width();
    let h = img.height();
    let r_i = radius as i32;
    let cx_i = cx as i32;
    let cy_i = cy as i32;

    let ring_inner = radius as f32;
    let ring_outer = (radius + 4) as f32;
    let mut ring_samples = Vec::new();

    for dy in -(r_i + 5)..=(r_i + 5) {
        for dx in -(r_i + 5)..=(r_i + 5) {
            let dist = ((dx * dx + dy * dy) as f32).sqrt();
            if dist >= ring_inner && dist <= ring_outer {
                let px = cx_i + dx;
                let py = cy_i + dy;
                if px >= 0 && px < w as i32 && py >= 0 && py < h as i32 {
                    let pixel = img.get_pixel(px as u32, py as u32);
                    ring_samples.push((dx as f32, dy as f32, pixel[0] as f32, pixel[1] as f32, pixel[2] as f32));
                }
            }
        }
    }

    if ring_samples.is_empty() {
        return;
    }

    for dy in -r_i..=r_i {
        for dx in -r_i..=r_i {
            let dist = ((dx * dx + dy * dy) as f32).sqrt();
            if dist <= ring_inner {
                let px = cx_i + dx;
                let py = cy_i + dy;
                if px >= 0 && px < w as i32 && py >= 0 && py < h as i32 {
                    let mut total_w = 0.0_f32;
                    let mut sum_r = 0.0_f32;
                    let mut sum_g = 0.0_f32;
                    let mut sum_b = 0.0_f32;

                    for (sx, sy, sr, sg, sb) in &ring_samples {
                        let ddx = dx as f32 - sx;
                        let ddy = dy as f32 - sy;
                        let d_sample = (ddx * ddx + ddy * ddy).sqrt();
                        let weight = 1.0 / (d_sample.powi(2) + 0.05);
                        total_w += weight;
                        sum_r += sr * weight;
                        sum_g += sg * weight;
                        sum_b += sb * weight;
                    }

                    if total_w > 0.0 {
                        let orig = img.get_pixel(px as u32, py as u32);
                        let feather = (dist / ring_inner).clamp(0.0, 1.0).powf(0.8);
                        let healed_r = sum_r / total_w;
                        let healed_g = sum_g / total_w;
                        let healed_b = sum_b / total_w;

                        let blend_factor = if feather < 0.65 { 1.0 } else { ((1.0 - feather) / 0.35).clamp(0.0, 1.0) };
                        let final_r = (healed_r * blend_factor + orig[0] as f32 * (1.0 - blend_factor)) as u8;
                        let final_g = (healed_g * blend_factor + orig[1] as f32 * (1.0 - blend_factor)) as u8;
                        let final_b = (healed_b * blend_factor + orig[2] as f32 * (1.0 - blend_factor)) as u8;

                        img.put_pixel(px as u32, py as u32, image::Rgba([final_r, final_g, final_b, orig[3]]));
                    }
                }
            }
        }
    }
}

pub(super) fn find_crop_and_heal_spot(base: &mut image::RgbaImage, crop: &image::RgbaImage) -> Option<(u32, u32, u32)> {
    let bw = base.width();
    let bh = base.height();
    let cw = crop.width();
    let ch = crop.height();
    if cw == 0 || ch == 0 || cw > bw || ch > bh {
        return None;
    }

    let step = if bw > 1200 || bh > 1200 { 3 } else if bw > 600 || bh > 600 { 2 } else { 1 };
    let mut best_diff = u64::MAX;
    let mut best_x = 0u32;
    let mut best_y = 0u32;

    let sample_points = 8;
    for y in (0..=bh - ch).step_by(step) {
        for x in (0..=bw - cw).step_by(step) {
            let mut diff = 0u64;
            for sy in 0..sample_points {
                let cy = sy * ch / sample_points;
                for sx in 0..sample_points {
                    let cx = sx * cw / sample_points;
                    let cp = crop.get_pixel(cx, cy);
                    let bp = base.get_pixel(x + cx, y + cy);
                    let dr = (cp[0] as i32 - bp[0] as i32).abs() as u64;
                    let dg = (cp[1] as i32 - bp[1] as i32).abs() as u64;
                    let db = (cp[2] as i32 - bp[2] as i32).abs() as u64;
                    diff += dr + dg + db;
                }
            }
            if diff < best_diff {
                best_diff = diff;
                best_x = x;
                best_y = y;
            }
        }
    }

    if step > 1 {
        let min_x = best_x.saturating_sub(step as u32);
        let max_x = (best_x + step as u32).min(bw - cw);
        let min_y = best_y.saturating_sub(step as u32);
        let max_y = (best_y + step as u32).min(bh - ch);
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let mut diff = 0u64;
                for sy in 0..12 {
                    let cy = sy * ch / 12;
                    for sx in 0..12 {
                        let cx = sx * cw / 12;
                        let cp = crop.get_pixel(cx, cy);
                        let bp = base.get_pixel(x + cx, y + cy);
                        let dr = (cp[0] as i32 - bp[0] as i32).abs() as u64;
                        let dg = (cp[1] as i32 - bp[1] as i32).abs() as u64;
                        let db = (cp[2] as i32 - bp[2] as i32).abs() as u64;
                        diff += dr + dg + db;
                    }
                }
                if diff < best_diff {
                    best_diff = diff;
                    best_x = x;
                    best_y = y;
                }
            }
        }
    }

    let center_x = best_x + cw / 2;
    let center_y = best_y + ch / 2;
    let radius = (cw.min(ch) / 4).clamp(4, 30);

    heal_spot_at(base, center_x, center_y, radius);
    Some((center_x, center_y, radius))
}
