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
use icons::{load_texture, ICONS};
use widgets::*;

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Launcher,
    Available,
    Licenses,
    Models,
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
    ViewLicense(String),
    RequestUninstall(usize),
    ConfirmUninstall(String),
    Install(Vec<String>),
    Relocate(usize),
    StudioLicense,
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
    installs: catalog::InstallQueue,
    locations: locations::Locations,
    studio: studio::Studio,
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

impl Launcher {
    pub fn new(cc: &eframe::CreationContext<'_>, exe_dir: PathBuf, file_args: Vec<PathBuf>) -> Self {
        let mut launcher = Self::from_local(&cc.egui_ctx, exe_dir, file_args, State::load());
        crate::self_update::cleanup_previous();
        let active = launcher.active_entries();
        if !active.is_empty() {
            crate::assoc::ensure_registered_for_current_path(&active);
        }
        launcher.updater.check_all_updates(launcher.update_repos(), false);
        launcher.check_launcher_update(false);
        launcher
    }

    fn from_local(ctx: &egui::Context, exe_dir: PathBuf, file_args: Vec<PathBuf>, state: State) -> Self {
        apply(ctx);
        let registry = apps::load_registry(&exe_dir);
        let apps_dir = apps::find_apps_dir(&exe_dir);
        let saves_dir = state
            .custom_saves_dir
            .as_deref()
            .map(PathBuf::from)
            .unwrap_or_else(|| apps::find_saves_dir(&exe_dir));
        let saves_dir_input = saves_dir.to_string_lossy().to_string();
        let custom_apps_dir = apps::find_custom_apps_dir(&exe_dir);
        let entries = apps::scan(&registry, &apps_dir, &exe_dir, &saves_dir, &state.install_roots);
        let icons = ICONS
            .iter()
            .filter_map(|(id, b)| load_texture(ctx, id, b, None).map(|t| (id.to_string(), t)))
            .collect();
        let logo = load_texture(ctx, "logo", include_bytes!("../../assets/logo-white.png"), Some(480));
        apps::log(&format!(
            "launcher started; apps dir = {}; saves dir = {}; total apps = {}",
            apps_dir.display(),
            saves_dir.display(),
            entries.len()
        ));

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
            installs: Default::default(),
            locations: Default::default(),
            studio: Default::default(),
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

        if launcher.installed_count() == 0 {
            launcher.tab = Tab::Available;
        }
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

    // A mod's launch directory belongs to the user. Never pass it to an in-place updater.
    fn can_update(&self, entry: &AppEntry) -> bool {
        crate::ai::pack(&entry.meta.id).is_none() && !entry.is_custom_mod && !entry.meta.web_app
            && entry.exe.is_some() && self.installed(entry)
            && (!self.state.install_roots.contains_key(&entry.meta.id) || apps::owned_install(&entry.dir, &entry.meta.id))
    }

    fn update_repos(&self) -> Vec<(String, String, bool)> {
        self.entries
            .iter()
            .filter(|e| self.can_update(e))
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
                self.can_update(e)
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
            .filter(|e| self.installed(e) && e.exe.is_some() && crate::ai::pack(&e.meta.id).is_none())
            .cloned()
            .collect()
    }

    fn is_ko(&self) -> bool {
        self.state.language == "ko"
    }

    fn toast(&mut self, msg: impl Into<String>, color: Color32) {
        self.toasts.push((msg.into(), color, Instant::now()));
    }

    fn refresh_status(&mut self) {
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
mod studio;
mod locations;
mod app_management;
mod cards;
mod catalog;
mod dialogs;
mod frame;
mod icons;
mod licenses;
mod navigation;
mod overlays;
mod progress;
mod repository;
mod settings;
mod views;
mod widgets;
