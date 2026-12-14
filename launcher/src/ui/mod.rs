//! Launcher UI: modern centered card redesign, multi-window launching, dynamic fallback icons, bilingual support.

use crate::apps::{self, AppEntry, Registry, Runner, State, Status};
use crate::theme::*;
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, ComboBox, Frame, Id, LayerId, Layout, Margin, Order, Rect, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, TextEdit, TextureHandle, UiBuilder,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const ICONS: &[(&str, &[u8])] = &[
    ("photocraft", include_bytes!("../../assets/icons/photocraft.png")),
    ("vectorcraft", include_bytes!("../../assets/icons/vectorcraft.png")),
    ("filmcraft", include_bytes!("../../assets/icons/filmcraft.png")),
    ("lightcraft", include_bytes!("../../assets/icons/lightcraft.png")),
    ("pdfcraft", include_bytes!("../../assets/icons/pdfcraft.png")),
    ("effectcraft", include_bytes!("../../assets/icons/effectcraft.png")),
    ("designcraft", include_bytes!("../../assets/icons/designcraft.png")),
    ("wordcraft", include_bytes!("../../assets/icons/wordcraft.png")),
    ("deckcraft", include_bytes!("../../assets/icons/deckcraft.png")),
    ("gridcraft", include_bytes!("../../assets/icons/gridcraft.png")),
    ("cadcraft", include_bytes!("../../assets/icons/cadcraft.png")),
    ("solidcraft", include_bytes!("../../assets/icons/solidcraft.png")),
    ("soundcraft", include_bytes!("../../assets/icons/soundcraft.png")),
    ("figcraft", include_bytes!("../../assets/icons/figcraft.png")),
    ("hop", include_bytes!("../../assets/icons/hop.png")),
    ("cutcraft", include_bytes!("../../assets/icons/cutcraft.png")),
    ("texturecraft", include_bytes!("../../assets/icons/texturecraft.png")),
    ("materialcraft", include_bytes!("../../assets/icons/materialcraft.png")),
    ("craft-anything", include_bytes!("../../assets/icons/craft-anything.png")),
];

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Launcher,
    Suite,
}

#[derive(PartialEq, Clone, Copy)]
enum Filter {
    All,
    Classic,
    New,
    Running,
}

/// Results of the launcher's own update, sent from background threads.
enum SelfUpdateEvent {
    /// A check finished; `manual` when the user asked for it.
    Checked { release: Option<crate::self_update::LauncherRelease>, manual: bool },
    /// The new binary is in place (path to start), or the update failed.
    Applied(Result<PathBuf, String>),
}

enum Action {
    Open(usize),
    Folder(PathBuf),
    Url(String),
    Rescan,
    /// Check the user's own GitHub for updates.
    CheckUpdates,
    /// Check the user's own GitHub and the original repositories (update center only).
    CheckAllSources,
    /// Replace the launcher itself with the newer release and restart it.
    UpdateLauncher,
    Update(usize),
    UpdateAll,
    EditRepo(String),
    ViewLicense(usize),
    RequestUninstall(usize),
    ConfirmUninstall(String),
    RestoreApp(usize),
}

pub struct Launcher {
    exe_dir: PathBuf,
    registry: Registry,
    apps_dir: PathBuf,
    saves_dir: PathBuf,
    saves_dir_input: String,
    custom_apps_dir: PathBuf,
    entries: Vec<AppEntry>,
    icons: HashMap<String, TextureHandle>,
    logo: Option<TextureHandle>,
    runner: Runner,
    updater: crate::updater::UpdateManager,
    state: State,
    saved_state: State,
    tab: Tab,
    filter: Filter,
    search: String,
    show_settings: bool,
    show_updates: bool,
    show_progress_modal: bool,
    toasts: Vec<(String, Color32, Instant)>,
    last_poll: Instant,
    pending_files: Vec<PathBuf>,
    /// App to start once its install finishes, plus the file the user asked it to open.
    launch_after_install: Option<(String, Option<PathBuf>)>,
    manual_check_requested: bool,
    /// The running check also asks the original repositories (started from the update center).
    upstream_check_requested: bool,
    /// Newer launcher published in the suite's latest release.
    launcher_release: Option<crate::self_update::LauncherRelease>,
    /// The launcher is downloading / swapping its own binary.
    self_updating: bool,
    /// A launcher release check is running in the background.
    launcher_check_pending: bool,
    self_update_tx: std::sync::mpsc::Sender<SelfUpdateEvent>,
    self_update_rx: std::sync::mpsc::Receiver<SelfUpdateEvent>,
    pub repo_editor_app: Option<String>,
    pub repo_editor_input: String,
    /// `(app_name, license_label, repo_url, full_text)` for the in-app license viewer dialog.
    license_modal: Option<(String, String, String, String)>,
    /// App ID pending user confirmation to uninstall and block from updates.
    uninstall_confirm: Option<String>,
}

fn load_texture(ctx: &egui::Context, name: &str, bytes: &[u8], max_w: Option<u32>) -> Option<TextureHandle> {
    let mut img = image::load_from_memory(bytes).ok()?;
    if let Some(mw) = max_w {
        if img.width() > mw {
            let h = (img.height() as f32 * mw as f32 / img.width() as f32).round() as u32;
            img = img.resize_exact(mw, h.max(1), image::imageops::FilterType::Lanczos3);
        }
    }
    let rgba = img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
    Some(ctx.load_texture(name, color, egui::TextureOptions::LINEAR))
}

impl Launcher {
    pub fn new(cc: &eframe::CreationContext<'_>, exe_dir: PathBuf, file_args: Vec<PathBuf>) -> Self {
        apply(&cc.egui_ctx);
        let registry = apps::load_registry(&exe_dir);
        let apps_dir = apps::find_apps_dir(&exe_dir);
        let state = State::load();
        let saves_dir = state
            .custom_saves_dir
            .as_deref()
            .map(PathBuf::from)
            .unwrap_or_else(|| apps::find_saves_dir(&exe_dir));
        let saves_dir_input = saves_dir.to_string_lossy().to_string();
        let custom_apps_dir = apps::find_custom_apps_dir(&exe_dir);
        let entries = apps::scan(&registry, &apps_dir, &exe_dir, &saves_dir);
        let icons = ICONS
            .iter()
            .filter_map(|(id, b)| load_texture(&cc.egui_ctx, id, b, None).map(|t| (id.to_string(), t)))
            .collect();
        let logo = load_texture(&cc.egui_ctx, "logo", include_bytes!("../../assets/logo-white.png"), Some(480));
        apps::log(&format!(
            "launcher started; apps dir = {}; saves dir = {}; total apps = {}",
            apps_dir.display(),
            saves_dir.display(),
            entries.len()
        ));

        crate::self_update::cleanup_previous();
        let (self_update_tx, self_update_rx) = std::sync::mpsc::channel();

        let mut launcher = Self {
            exe_dir: exe_dir.clone(),
            registry,
            apps_dir,
            saves_dir,
            saves_dir_input,
            custom_apps_dir,
            entries,
            icons,
            logo,
            runner: Runner::default(),
            updater: crate::updater::UpdateManager::new(exe_dir.clone()),
            saved_state: state.clone(),
            state,
            tab: Tab::Launcher,
            filter: Filter::All,
            search: String::new(),
            show_settings: false,
            show_updates: false,
            show_progress_modal: false,
            toasts: Vec::new(),
            last_poll: Instant::now(),
            pending_files: file_args,
            launch_after_install: None,
            manual_check_requested: false,
            upstream_check_requested: false,
            launcher_release: None,
            self_updating: false,
            launcher_check_pending: false,
            self_update_tx,
            self_update_rx,
            repo_editor_app: None,
            repo_editor_input: String::new(),
            license_modal: None,
            uninstall_confirm: None,
        };

        // Auto-register file associations on startup for active (non-disabled) apps only.
        let active_entries: Vec<AppEntry> = launcher
            .entries
            .iter()
            .filter(|e| !launcher.state.disabled_apps.contains(&e.meta.id))
            .cloned()
            .collect();
        crate::assoc::ensure_registered_for_current_path(&active_entries);

        // Startup check: only the user's own GitHub. Original repositories are asked only when
        // the user checks versions in the update center.
        let repos = launcher.update_repos();
        launcher.updater.check_all_updates(repos, false);
        // The launcher itself is released on my GitHub too, so it is checked on every start.
        launcher.check_launcher_update(false);

        launcher
    }

    /// Asks the suite's latest release for a newer launcher in the background.
    fn check_launcher_update(&mut self, manual: bool) {
        self.launcher_check_pending = true;
        let tx = self.self_update_tx.clone();
        std::thread::spawn(move || {
            let release = crate::self_update::check();
            let _ = tx.send(SelfUpdateEvent::Checked { release, manual });
        });
    }

    /// (app id, repository to check, whether the user linked that repository) for every app.
    fn update_repos(&self) -> Vec<(String, String, bool)> {
        self.entries
            .iter()
            .filter(|e| !self.state.disabled_apps.contains(&e.meta.id))
            .map(|e| {
                let is_custom = self.state.custom_repos.contains_key(&e.meta.id);
                let r = self.state.custom_repos.get(&e.meta.id).cloned().unwrap_or_else(|| e.meta.repo.clone());
                (e.meta.id.clone(), r, is_custom)
            })
            .collect()
    }

    /// Updates from the user's own GitHub: these are announced on the main screen.
    fn available_update_count(&self) -> usize {
        self.update_count(crate::updater::UpdateSource::Mine)
    }

    /// Installed apps whose pending update comes from `source`.
    fn update_count(&self, source: crate::updater::UpdateSource) -> usize {
        self.entries
            .iter()
            .filter(|e| {
                !self.state.disabled_apps.contains(&e.meta.id)
                    && self
                        .updater
                        .pending_update(&e.meta.id, e.version.as_deref())
                        .is_some_and(|(s, _)| s == source)
            })
            .count()
    }

    pub(super) fn is_disabled(&self, id: &str) -> bool {
        self.state.disabled_apps.contains(id)
    }

    pub(super) fn active_entries(&self) -> Vec<AppEntry> {
        self.entries
            .iter()
            .filter(|e| !self.state.disabled_apps.contains(&e.meta.id))
            .cloned()
            .collect()
    }

    fn is_ko(&self) -> bool {
        self.state.language == "ko"
    }

    fn toast(&mut self, msg: impl Into<String>, color: Color32) {
        self.toasts.push((msg.into(), color, Instant::now()));
    }

    fn set_saves_dir(&mut self, new_path: PathBuf) {
        if let Err(e) = std::fs::create_dir_all(&new_path) {
            let msg = if self.is_ko() {
                format!("폴더를 생성하거나 접근할 수 없습니다: {e}")
            } else {
                format!("Failed to access or create directory: {e}")
            };
            self.toast(msg, ERR);
            return;
        }
        self.saves_dir = new_path.clone();
        self.saves_dir_input = new_path.to_string_lossy().to_string();
        self.state.custom_saves_dir = Some(self.saves_dir_input.clone());
        self.state.save();
        self.saved_state = self.state.clone();

        for e in &mut self.entries {
            let app_save = self.saves_dir.join(e.meta.name());
            let _ = std::fs::create_dir_all(&app_save);
            e.save_dir = app_save;
        }
        let msg = if self.is_ko() {
            format!("작업 파일 저장 위치를 변경했습니다: {}", self.saves_dir.display())
        } else {
            format!("Saved files folder updated: {}", self.saves_dir.display())
        };
        self.toast(msg, OK);
    }

    fn reset_saves_dir(&mut self) {
        let def = apps::find_saves_dir(&self.exe_dir);
        self.saves_dir = def.clone();
        self.saves_dir_input = def.to_string_lossy().to_string();
        self.state.custom_saves_dir = None;
        self.state.save();
        self.saved_state = self.state.clone();

        for e in &mut self.entries {
            let app_save = self.saves_dir.join(e.meta.name());
            let _ = std::fs::create_dir_all(&app_save);
            e.save_dir = app_save;
        }
        let msg = if self.is_ko() {
            "작업 파일 저장 위치를 기본값으로 초기화했습니다."
        } else {
            "Reset saved files folder to default."
        };
        self.toast(msg, OK);
    }

    fn browse_saves_dir(&mut self) {
        // Native folder picker via rfd. The previous PowerShell picker decoded its stdout as UTF-8
        // while PowerShell wrote the OEM code page, so Korean folder names came back garbled.
        let title = if self.is_ko() {
            "작업 파일 저장 위치(SavedFiles) 선택"
        } else {
            "Select SavedFiles folder"
        };
        let mut dialog = rfd::FileDialog::new().set_title(title);
        if self.saves_dir.is_dir() {
            dialog = dialog.set_directory(&self.saves_dir);
        }
        if let Some(path) = dialog.pick_folder() {
            self.set_saves_dir(path);
        }
    }

    fn refresh_status(&mut self) {
        self.runner.poll();
        for e in &mut self.entries {
            e.status = match (&e.exe, self.runner.is_running(&e.meta.id)) {
                (None, _) => Status::NotInstalled,
                (Some(_), true) => Status::Running,
                (Some(_), false) => Status::Installed,
            };
        }
    }
}

mod actions;
mod views;
mod dialogs;
mod overlays;
mod frame;
mod widgets;

#[allow(unused_imports)]
pub use actions::*;
#[allow(unused_imports)]
pub use views::*;
#[allow(unused_imports)]
pub use dialogs::*;
#[allow(unused_imports)]
pub use overlays::*;
#[allow(unused_imports)]
pub use widgets::*;
