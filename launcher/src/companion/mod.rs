//! ArtCraft AI Companion - Floating bottom-right AI assistant widget
//! Supports multimodal image pasting (Ctrl+V), editing requests, and integration with Craft apps.

use crate::apps::{fmt_date, now_secs, AppEntry};
use eframe::egui::{
    self, vec2, Align, Color32, Frame, Key, Layout, Margin,
    RichText, ScrollArea, Stroke, TextureHandle, Ui, ViewportBuilder,
    ViewportId,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;

// Design Tokens (matching custom dark design system)
#[allow(dead_code)]
const BG_COMPANION: Color32 = Color32::from_rgb(0x13, 0x16, 0x20);
#[allow(dead_code)]
const CARD_BG: Color32 = Color32::from_rgb(0x18, 0x18, 0x1E);
#[allow(dead_code)]
const ACCENT_DEFAULT: Color32 = Color32::from_rgb(0x68, 0x98, 0xFF);
#[allow(dead_code)]
const TEXT_MAIN: Color32 = Color32::from_rgb(0xEE, 0xEE, 0xF2);
const TEXT_MUTED: Color32 = Color32::from_rgb(0x8E, 0x8E, 0x9A);
#[allow(dead_code)]
const BORDER_COLOR: Color32 = Color32::from_rgb(0x2A, 0x2A, 0x34);

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiProvider {
    Gemini,
    Claude,
    OpenAi,
    Ollama,
}

impl Default for AiProvider {
    fn default() -> Self {
        Self::Gemini
    }
}

impl AiProvider {
    pub fn label(self) -> &'static str {
        match self {
            Self::Gemini => "Google Gemini",
            Self::Claude => "Anthropic Claude",
            Self::OpenAi => "OpenAI Codex / ChatGPT",
            Self::Ollama => "Ollama (로컬)",
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Claude,
            2 => Self::OpenAi,
            3 => Self::Ollama,
            _ => Self::Gemini,
        }
    }

    pub fn to_u8(self) -> u8 {
        match self {
            Self::Gemini => 0,
            Self::Claude => 1,
            Self::OpenAi => 2,
            Self::Ollama => 3,
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
    #[allow(dead_code)]
    System,
}

#[derive(Clone, Debug)]
pub struct ActionResult {
    pub label: String,
    pub file_path: PathBuf,
    pub app_id: String,
    pub auto_open: bool,
    #[allow(dead_code)]
pub can_paste: bool,
    #[allow(dead_code)]
    pub can_overwrite: bool,
    pub original_path: Option<PathBuf>,
}

impl ActionResult {
    pub fn for_file(label: impl Into<String>, app_id: impl Into<String>, file_path: PathBuf, auto_open: bool) -> Self {
        Self {
            label: label.into(),
            file_path,
            app_id: app_id.into(),
            auto_open,
            can_paste: false,
            can_overwrite: false,
            original_path: None,
        }
    }

    #[allow(dead_code)]
    pub fn for_image(
        label: impl Into<String>,
        app_id: impl Into<String>,
        file_path: PathBuf,
        original_path: Option<PathBuf>,
    ) -> Self {
        Self {
            label: label.into(),
            file_path,
            app_id: app_id.into(),
            auto_open: false,
            can_paste: true,
            can_overwrite: original_path.is_some(),
            original_path,
        }
    }

    pub fn for_live_edit(
        app_id: impl Into<String>,
        file_path: PathBuf,
        original_path: Option<PathBuf>,
    ) -> Self {
        Self {
            label: "⚡ 실시간 반영 완료".to_string(),
            file_path,
            app_id: app_id.into(),
            auto_open: false,
            can_paste: true,
            can_overwrite: original_path.is_some(),
            original_path,
        }
    }
}

pub struct ChatMessage {
    pub role: Role,
    pub text: String,
    pub image_preview: Option<TextureHandle>,
    #[allow(dead_code)]
    pub image_path: Option<PathBuf>,
    pub action_result: Option<ActionResult>,
    #[allow(dead_code)]
    pub timestamp: u64,
}

enum AsyncResponse {
    Success {
        text: String,
        updated_image: Option<image::RgbaImage>,
        action: Option<ActionResult>,
    },
    Error(String),
}

pub struct CompanionState {
    pub is_open: bool,
    pub is_minimized: bool,
    pub auto_show_on_launch: bool,
    pub target_app: Option<String>,
    pub messages: Vec<ChatMessage>,
    pub input_text: String,
    pub pending_image: Option<(image::RgbaImage, TextureHandle, PathBuf)>,
    pub working_image: Option<image::RgbaImage>,
    pub working_preview: Option<TextureHandle>,
    pub is_busy: bool,
    pub api_key: String,
    pub provider: AiProvider,
    pub model_name: String,
    pub base_url: String,
    pub show_settings_panel: bool,
    #[allow(dead_code)]
    pub show_toolbar_button: bool,
    pub show_view_menu: bool,
    pub require_approval: bool,
    pub pending_approval: Option<ActionResult>,
    pub selected_agent: String,
    pub is_connected: bool,
    pub show_acp_install_guide: bool,
    pub attach_view: bool,
    pub attach_selection: bool,
    pub edit_mode: String,
    #[allow(dead_code)]
    pub last_toolbar_pos: Option<[f32; 2]>,
    #[allow(dead_code)]
    pub last_toolbar_size: Option<[f32; 2]>,
    pub status_msg: Option<String>,
    #[allow(dead_code)]
    pub v_was_down: bool,
    pub last_dock_pos: Option<[f32; 2]>,
    pub last_dock_size: Option<[f32; 2]>,
    #[allow(dead_code)]
pub side_menu_detected: bool,
    #[allow(dead_code)]
pub last_side_menu_check: u64,
    #[allow(dead_code)]
pub dock_beside_sidebar: bool,
    #[allow(dead_code)]
pub native_sidebar_px: f32,
    #[allow(dead_code)]
pub last_sidebar_check: u64,
    resp_sender: Sender<AsyncResponse>,
    resp_receiver: Receiver<AsyncResponse>,
}

impl Default for CompanionState {
    fn default() -> Self {
        Self::new_for_app("photocraft", "PhotoCraft")
    }
}

impl CompanionState {
    #[allow(dead_code)]
    pub fn new() -> Self {
        Self::default()
    }

        pub fn new_for_app(app_id: &str, _app_name: &str) -> Self {
        let (tx, rx) = channel();
        // Start with an empty message history so the native SolidCraft "Set up an assistant" screen appears!
        let messages = Vec::new();

        Self {
            is_open: true,
            is_minimized: true,
            auto_show_on_launch: true,
            target_app: Some(app_id.to_string()),
            messages,
            input_text: String::new(),
            pending_image: None,
            working_image: None,
            working_preview: None,
            is_busy: false,
            api_key: String::new(),
            provider: AiProvider::Gemini,
            model_name: "gemini-2.5-flash".to_string(),
            base_url: "https://generativelanguage.googleapis.com".to_string(),
            show_settings_panel: false,
            show_toolbar_button: false,
            show_view_menu: false,
            require_approval: true,
            pending_approval: None,
            selected_agent: "No agent found".to_string(),
            is_connected: false,
            show_acp_install_guide: true,
            attach_view: true,
            attach_selection: false,
            edit_mode: "Edits".to_string(),
            last_toolbar_pos: None,
            last_toolbar_size: None,
            status_msg: None,
            v_was_down: false,
            last_dock_pos: None,
            last_dock_size: None,
            side_menu_detected: false,
            last_side_menu_check: 0,
            dock_beside_sidebar: false,
            native_sidebar_px: 0.0,
            last_sidebar_check: 0,
            resp_sender: tx,
            resp_receiver: rx,
        }
    }
/// Sets the active app context and opens the companion
    #[allow(dead_code)]
    pub fn activate_for_app(&mut self, app_id: &str) {
        self.target_app = Some(app_id.to_string());
        if self.auto_show_on_launch {
            self.is_open = true;
            self.is_minimized = false;
        }
    }

    /// Loads an image file from path into pending_image
    pub fn load_image_file(&mut self, ctx: &egui::Context, path: &Path) -> bool {
        if let Ok(dyn_img) = image::open(path) {
            let rgba = dyn_img.to_rgba8();
            let thumb = image::imageops::thumbnail(&rgba, 240, 240);
            let size = [thumb.width() as usize, thumb.height() as usize];
            let color_img = egui::ColorImage::from_rgba_unmultiplied(size, thumb.as_flat_samples().as_slice());
            let tex = ctx.load_texture("attached_preview", color_img, Default::default());
            self.working_image = Some(rgba.clone());
            self.working_preview = Some(tex.clone());
            self.pending_image = Some((rgba, tex, path.to_path_buf()));
            self.status_msg = Some("📸 사진 파일이 첨부되었습니다.".to_string());
            true
        } else {
            false
        }
    }

    /// Copies an RGBA image to the system clipboard (Windows CF_DIBV5 / 32-bit transparent)
    pub fn copy_image_to_clipboard(rgba: &image::RgbaImage) -> bool {
        if let Ok(mut clip) = arboard::Clipboard::new() {
            let img_data = arboard::ImageData {
                width: rgba.width() as usize,
                height: rgba.height() as usize,
                bytes: std::borrow::Cow::Borrowed(rgba.as_raw()),
            };
            clip.set_image(img_data).is_ok()
        } else {
            false
        }
    }

    /// Copies plain text to the system clipboard
    pub fn copy_text_to_clipboard(text: &str) -> bool {
        if let Ok(mut clip) = arboard::Clipboard::new() {
            clip.set_text(text.to_string()).is_ok()
        } else {
            false
        }
    }

    /// Brings target window to foreground and sends Ctrl+V to paste the clipboard image
    #[allow(dead_code)]
    #[cfg(windows)]
    pub fn paste_to_window(pids: &[u32], app_name: &str) -> bool {
        use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetWindow, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
            SetForegroundWindow, ShowWindow, GW_OWNER, SW_RESTORE,
        };
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::keybd_event;
        const KEYEVENTF_KEYUP: u32 = 0x0002;

        struct Ctx {
            pids: Vec<u32>,
            name: String,
            found: HWND,
            best_area: i64,
        }

        unsafe extern "system" fn cb(hwnd: HWND, lp: LPARAM) -> BOOL {
            let ctx = &mut *(lp as *mut Ctx);
            if IsWindowVisible(hwnd) == 0 {
                return 1;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == std::process::id() {
                return 1;
            }
            let pid_matched = !ctx.pids.is_empty() && ctx.pids.contains(&pid);

            let mut buf = [0u16; 256];
            let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            let title = if len > 0 {
                String::from_utf16_lossy(&buf[..len as usize])
            } else {
                String::new()
            };

            let lower_title = title.to_lowercase();
            // Never target our own AI companion dock or ArtCraft Studio launcher
            if lower_title.ends_with(" ai")
                || lower_title.ends_with(" assistant")
                || lower_title.ends_with(" toolbar")
                || lower_title.contains("ai 도우미")
                || lower_title.contains("artcraft studio")
            {
                return 1;
            }

            let mut matched = pid_matched;
            if !matched && !title.is_empty() {
                let lower_name = ctx.name.to_lowercase();
                if (!lower_name.is_empty() && lower_title.contains(&lower_name))
                    || lower_title.contains("photocraft")
                    || lower_title.contains("photopea")
                    || lower_title.contains("layer 0")
                    || lower_title.contains("rgb/8")
                    || lower_title.contains(".png")
                    || lower_title.contains(".jpg")
                    || lower_title.contains(".psd")
                {
                    matched = true;
                }
            }

            if matched && GetWindow(hwnd, GW_OWNER).is_null() {
                let mut r: RECT = std::mem::zeroed();
                if GetWindowRect(hwnd, &mut r) != 0 {
                    let w = (r.right - r.left) as i64;
                    let h = (r.bottom - r.top) as i64;
                    if w >= 350 && h >= 250 {
                        let area = w * h;
                        if area > ctx.best_area {
                            ctx.best_area = area;
                            ctx.found = hwnd;
                        }
                    }
                }
            }
            1
        }

        let mut ctx = Ctx {
            pids: pids.to_vec(),
            name: app_name.to_string(),
            found: std::ptr::null_mut(),
            best_area: 0,
        };

        unsafe {
            EnumWindows(Some(cb), &mut ctx as *mut Ctx as LPARAM);
            if ctx.found.is_null() {
                return false;
            }

            if IsIconic(ctx.found) != 0 {
                ShowWindow(ctx.found, SW_RESTORE);
            }
            SetForegroundWindow(ctx.found);

            std::thread::sleep(std::time::Duration::from_millis(120));

            // Press Ctrl+V
            keybd_event(0x11 /* VK_CONTROL */, 0, 0, 0);
            keybd_event(0x56 /* 'V' */, 0, 0, 0);
            keybd_event(0x56 /* 'V' */, 0, KEYEVENTF_KEYUP, 0);
            keybd_event(0x11 /* VK_CONTROL */, 0, KEYEVENTF_KEYUP, 0);
            true
        }
    }

    #[cfg(not(windows))]
    pub fn paste_to_window(_pids: &[u32], _app_name: &str) -> bool {
        false
    }

    /// Tries to paste an image from the system clipboard (supports bitmap data, copied file paths, and retries)
    #[allow(dead_code)]
pub fn try_paste_image(&mut self, ctx: &egui::Context, temp_dir: &Path) -> bool {
        for attempt in 0..4 {
            if attempt > 0 {
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
            let Ok(mut clip) = arboard::Clipboard::new() else {
                continue;
            };

            // 1. Try bitmap image (e.g. from Snipping Tool, browser "Copy image", Paint)
            if let Ok(img_data) = clip.get_image() {
                let width = img_data.width as u32;
                let height = img_data.height as u32;
                let raw_bytes = img_data.bytes.into_owned();

                if let Some(rgba) = image::RgbaImage::from_raw(width, height, raw_bytes) {
                    let _ = std::fs::create_dir_all(temp_dir);
                    let filename = format!("pasted_img_{}.png", now_secs());
                    let img_path = temp_dir.join(filename);

                    // Save full resolution asynchronously so UI never hangs
                    let rgba_save = rgba.clone();
                    let path_save = img_path.clone();
                    std::thread::spawn(move || {
                        let _ = rgba_save.save(&path_save);
                    });

                    // Fast thumbnail for egui UI
                    let thumb = image::imageops::thumbnail(&rgba, 240, 240);
                    let size = [thumb.width() as usize, thumb.height() as usize];
                    let color_img = egui::ColorImage::from_rgba_unmultiplied(size, thumb.as_flat_samples().as_slice());
                    let tex = ctx.load_texture("pasted_preview", color_img, Default::default());

                    self.working_image = Some(rgba.clone());
                    self.working_preview = Some(tex.clone());
                    self.pending_image = Some((rgba, tex, img_path));
                    self.status_msg = Some("📸 클립보드 이미지가 첨부되었습니다. (Ctrl+V)".to_string());
                    return true;
                }
            }

            // 2. Try file path in clipboard text (copied from Explorer or path)
            if let Ok(text) = clip.get_text() {
                for line in text.lines() {
                    let cleaned = line.trim().trim_matches('"').trim_matches('\'');
                    let p = PathBuf::from(cleaned);
                    if p.is_file() {
                        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase();
                        if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp") {
                            if self.load_image_file(ctx, &p) {
                                return true;
                            }
                        }
                    }
                }
            }
        }
        false
    }

    /// Polls background AI response and updates working image
    pub fn poll_response(&mut self, ctx: &egui::Context, _pids: &[u32], _app_name: &str) -> Option<(String, PathBuf)> {
        let auto_open: Option<(String, PathBuf)> = None;
        if let Ok(resp) = self.resp_receiver.try_recv() {
            self.is_busy = false;
            match resp {
                AsyncResponse::Success { text, updated_image, action } => {
                    let mut preview = None;
                    if let Some(rgba) = updated_image {
                        Self::copy_image_to_clipboard(&rgba);
                        let thumb = image::imageops::thumbnail(&rgba, 320, 320);
                        let size = [thumb.width() as usize, thumb.height() as usize];
                        let color_img = egui::ColorImage::from_rgba_unmultiplied(size, thumb.as_flat_samples().as_slice());
                        let tex = ctx.load_texture(format!("working_preview_{}", now_secs()), color_img, Default::default());
                        self.working_image = Some(rgba);
                        self.working_preview = Some(tex.clone());
                        preview = Some(tex);
                    }
                    if let Some(act) = &action {
                        if self.require_approval {
                            self.pending_approval = Some(act.clone());
                        } else if act.auto_open {
                            // Load into the app that is already open; never spawn a new window
                            let _ = live_open_via_rpc(&act.app_id, &act.file_path);
                        }
                    }
                    self.messages.push(ChatMessage {
                        role: Role::Assistant,
                        text,
                        image_preview: preview,
                        image_path: None,
                        action_result: action,
                        timestamp: now_secs(),
                    });
                }
                AsyncResponse::Error(err) => {
                    self.messages.push(ChatMessage {
                        role: Role::Assistant,
                        text: format!("⚠️ 요청 처리 중 오류가 발생했습니다: {err}"),
                        image_preview: None,
                        image_path: None,
                        action_result: None,
                        timestamp: now_secs(),
                    });
                }
            }
        }
        auto_open
    }

    /// Sends the current user prompt and attached/working image
    pub fn send(&mut self, saves_base: &Path) {
        let text = self.input_text.trim().to_string();
        if text.is_empty() && self.pending_image.is_none() && self.working_image.is_none() {
            return;
        }

        let pending_img = self.pending_image.take();
        let (img_preview, img_path, rgba_img) = if let Some((rgba, tex, path)) = pending_img {
            self.working_image = Some(rgba.clone());
            self.working_preview = Some(tex.clone());
            (Some(tex), Some(path), Some(rgba))
        } else if let Some(working) = &self.working_image {
            (self.working_preview.clone(), None, Some(working.clone()))
        } else {
            (None, None, None)
        };

        // Add user message to chat history
        self.messages.push(ChatMessage {
            role: Role::User,
            text: if text.is_empty() { "이미지 편집 요청".to_string() } else { text.clone() },
            image_preview: img_preview,
            image_path: img_path.clone(),
            action_result: None,
            timestamp: now_secs(),
        });

        self.input_text.clear();
        self.is_busy = true;

        let tx = self.resp_sender.clone();
        let target_app = self.target_app.clone().unwrap_or_else(|| "photocraft".to_string());
        let app_folder = match target_app.to_lowercase().as_str() {
            "photocraft" => "PhotoCraft",
            "wordcraft" => "WordCraft",
            "cadcraft" => "CADCraft",
            "solidcraft" => "SolidCraft",
            "deckcraft" => "DeckCraft",
            "designcraft" => "DesignCraft",
            "effectcraft" => "EffectCraft",
            "figcraft" => "FigCraft",
            "filmcraft" => "FilmCraft",
            "gridcraft" => "GridCraft",
            "hop" => "HopCraft",
            "lightcraft" => "LightCraft",
            "pdfcraft" => "PdfCraft",
            "soundcraft" => "SoundCraft",
            "vectorcraft" => "VectorCraft",
            _ => &target_app,
        };
        let saves_dir = saves_base.join(app_folder);
        let api_key = self.api_key.trim().to_string();
        let provider = self.provider;

        thread::spawn(move || {
            let res = process_ai_request(&target_app, &text, rgba_img, img_path, &saves_dir, &api_key, provider);
            match res {
                Ok((reply, updated_img, action)) => {
                    let _ = tx.send(AsyncResponse::Success { text: reply, updated_image: updated_img, action });
                }
                Err(err) => {
                    let _ = tx.send(AsyncResponse::Error(err));
                }
            }
        });
    }

    /// Saves the current working image to disk upon user request/completion
    #[allow(dead_code)]
    pub fn save_working_image(&mut self, saves_base: &Path) -> Option<PathBuf> {
        let rgba = self.working_image.as_ref()?;
        let target_app = self.target_app.clone().unwrap_or_else(|| "photocraft".to_string());
        let app_folder = match target_app.to_lowercase().as_str() {
            "photocraft" => "PhotoCraft",
            "wordcraft" => "WordCraft",
            "cadcraft" => "CADCraft",
            "solidcraft" => "SolidCraft",
            "deckcraft" => "DeckCraft",
            "designcraft" => "DesignCraft",
            "effectcraft" => "EffectCraft",
            "figcraft" => "FigCraft",
            "filmcraft" => "FilmCraft",
            "gridcraft" => "GridCraft",
            "hop" => "HopCraft",
            "lightcraft" => "LightCraft",
            "pdfcraft" => "PdfCraft",
            "soundcraft" => "SoundCraft",
            "vectorcraft" => "VectorCraft",
            _ => &target_app,
        };
        let saves_dir = saves_base.join(app_folder);
        let _ = std::fs::create_dir_all(&saves_dir);
        let timestamp = now_secs();
        let out_name = format!("completed_{timestamp}.png");
        let out_path = saves_dir.join(&out_name);

        if rgba.save(&out_path).is_ok() {
            let msg = format!(
                "💾 작업하신 이미지가 최종 완성되어 안전하게 저장되었습니다!\n- 저장 위치: {}\n\n아래 버튼을 누르면 언제든 {target_app}에서 새 캔버스로 열어 확인할 수 있습니다.",
                out_path.display()
            );
            self.messages.push(ChatMessage {
                role: Role::Assistant,
                text: msg,
                image_preview: self.working_preview.clone(),
                image_path: Some(out_path.clone()),
                action_result: Some(ActionResult::for_image(
                    format!("{target_app}에서 열기"),
                    target_app,
                    out_path.clone(),
                    None,
                )),
                timestamp: now_secs(),
            });
            Some(out_path)
        } else {
            None
        }
    }
}

mod panel;
mod rpc;
mod cad;
mod photo;
mod engine;
mod generators;

#[allow(unused_imports)]
pub use panel::*;
#[allow(unused_imports)]
pub use rpc::*;
#[allow(unused_imports)]
pub use cad::*;
#[allow(unused_imports)]
pub use photo::*;
#[allow(unused_imports)]
pub use engine::*;
#[allow(unused_imports)]
pub use generators::*;
