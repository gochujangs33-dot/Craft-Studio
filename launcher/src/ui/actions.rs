//! User actions: launching apps, routing opened files and applying toolbar/menu actions.

#[allow(unused_imports)]
use super::*;

impl Launcher {

    /// Launches an independent instance (supports opening multiple windows of the same or different apps).
    pub(super) fn launch(&mut self, ctx: &egui::Context, idx: usize, file: Option<&Path>) {
        let e = &self.entries[idx];
        if !self.installed(e) { return; }
        if !e.is_custom_mod && e.meta.id == crate::cardcraft::ID {
            let Some(path) = &e.exe else { return };
            match crate::cardcraft::open(path) {
                Ok(()) => { self.state.last_opened.insert(e.meta.id.clone(), apps::now_secs()); }
                Err(err) => {
                    let msg = if self.is_ko() { "CardCraft를 열 수 없습니다. 설치 파일과 기본 브라우저를 확인하세요." }
                              else { "Cannot open CardCraft. Check the installed file and default browser." };
                    self.toast(format!("{msg} {err}"), ERR);
                }
            }
            return;
        }
        if !e.is_custom_mod && crate::ai::pack(&e.meta.id).is_some() {
            self.open_studio(idx);
            return;
        }
        let Some(exe) = e.exe.clone() else {
            if e.meta.web_app {
                ctx.open_url(egui::OpenUrl::new_tab(e.meta.website.clone()));
            }
            return;
        };
        let (id, name, save_dir) = (e.meta.id.clone(), e.meta.name(), e.save_dir.clone());

        // Always launch as a new independent process (multi-window multitasking)
        match self.runner.launch(&id, &exe, &save_dir, file) {
            Ok(pid) => {
                apps::log(&format!("launched {id} (pid {pid}) exe={exe:?} file={file:?} save_dir={save_dir:?}"));
                self.state.last_opened.insert(id.clone(), apps::now_secs());
                let run_count = self.runner.pids(&id).len();
                let what = if self.is_ko() {
                    if run_count > 1 {
                        format!("{name} 새 창 실행 (현재 {run_count}개 창)")
                    } else {
                        format!("{name} 시작 중…")
                    }
                } else {
                    if run_count > 1 {
                        format!("Opened new window for {name} ({run_count} running)")
                    } else {
                        format!("Starting {name}…")
                    }
                };
                self.toast(what, OK);
                if self.state.minimize_on_open {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
            }
            Err(err) => {
                apps::log(&format!("failed to open {id}: {err}"));
                let msg = if self.is_ko() {
                    format!("{name} 실행 실패: {err}")
                } else {
                    format!("Could not open {name}: {err}")
                };
                self.toast(msg, ERR);
            }
        }
        self.refresh_status();
    }

    pub(super) fn open_file(&mut self, ctx: &egui::Context, path: &Path) {
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        match self.entries.iter().position(|e| {
            self.installed(e) && e.exe.is_some()
                && e.meta.extensions.iter().any(|x| *x == ext)
        }) {
            Some(idx) => {
                if ext == "indd" || ext == "indt" {
                    let tip = if self.is_ko() {
                        "💡 인디자인 파일은 어도비 인디자인에서 '내보내기(Export) ▸ IDML(*.idml)'로 저장된 파일이 가장 정확하게 호환됩니다."
                    } else {
                        "💡 InDesign files open best when exported as InDesign Markup (.idml)."
                    };
                    self.toast(tip, MUTED);
                }
                self.launch(ctx, idx, Some(path));
            }
            None => {
                let msg = if self.is_ko() {
                    format!(".{ext} 파일을 열 수 있는 앱이 설치되지 않았습니다. 미설치 앱에서 확인하세요.")
                } else {
                    format!("No installed app opens .{ext} files. Check Not installed.")
                };
                self.toast(msg, ERR);
            }
        }
    }

    pub(super) fn apply_action(&mut self, ctx: &egui::Context, a: Action) {
        match a {
            Action::Open(i) => self.launch(ctx, i, None),
            Action::Folder(p) => {
                let _ = std::fs::create_dir_all(&p);
                #[cfg(windows)]
                let res = std::process::Command::new("explorer").arg(&p).spawn();
                #[cfg(target_os = "macos")]
                let res = std::process::Command::new("open").arg(&p).spawn();
                #[cfg(all(not(windows), not(target_os = "macos")))]
                let res = std::process::Command::new("xdg-open").arg(&p).spawn();
                if let Err(e) = res {
                    self.toast(format!("Could not open folder: {e}"), ERR);
                }
            }
            Action::Url(u) => ctx.open_url(egui::OpenUrl::new_tab(u)),
            Action::Rescan => {
                self.entries = apps::scan(&self.registry, &self.apps_dir, &self.exe_dir, &self.saves_dir, &self.state.install_roots);
                self.refresh_status();
                let n = self.installed_count();
                let msg = if self.is_ko() {
                    format!("앱 및 저장 폴더 다시 스캔: 총 {n}개 프로그램 등록됨")
                } else {
                    format!("Rescanned apps: {n} apps loaded")
                };
                self.toast(msg, MUTED);
            }
            Action::CheckUpdates | Action::CheckAllSources => {
                let upstream = matches!(a, Action::CheckAllSources);
                if self.updater.is_checking {
                    return;
                }
                self.manual_check_requested = true;
                self.upstream_check_requested = upstream;
                let repos = self.update_repos();
                self.updater.check_all_updates(repos, upstream);
                self.check_launcher_update(true);
                let msg = match (self.is_ko(), upstream) {
                    (true, true) => "내 깃허브와 원본 저장소의 최신 버전을 확인하고 있습니다...",
                    (true, false) => "내 깃허브의 최신 버전 정보를 확인하고 있습니다...",
                    (false, true) => "Checking my GitHub and the original repositories...",
                    (false, false) => "Checking my GitHub for updates...",
                };
                self.toast(msg, OK);
            }
            Action::UpdateLauncher => {
                let Some(rel) = self.launcher_release.clone() else { return };
                if self.installs.running() || self.updater.has_active_updates() {
                    self.toast(if self.is_ko() { "앱 설치가 끝난 후 런처를 업데이트하세요." } else { "Wait until app installs finish." }, WARN);
                    return;
                }
                if self.self_updating {
                    return;
                }
                self.self_updating = true;
                self.state.save();
                let msg = if self.is_ko() {
                    format!("런처 v{} 다운로드 중... 완료되면 자동으로 다시 시작합니다.", rel.version)
                } else {
                    format!("Downloading launcher v{}... it restarts automatically when done.", rel.version)
                };
                let tx = self.self_update_tx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(SelfUpdateEvent::Applied(crate::self_update::apply(&rel)));
                });
                self.toast(msg, OK);
            }
            Action::Update(i) => {
                let e = &self.entries[i];
                if !self.can_update(e) {
                    return;
                }
                let name = e.meta.name();
                if self.runner.is_running(&e.meta.id) {
                    let msg = if self.is_ko() {
                        format!("{name} 실행 중입니다. 프로그램을 종료한 후 업데이트를 진행해주세요.")
                    } else {
                        format!("{name} is currently running. Please close it before updating.")
                    };
                    self.toast(msg, ERR);
                } else if !self.updater.is_updating(&e.meta.id) {
                    self.show_progress_modal = true;
                    let target_repo = self.state.custom_repos.get(&e.meta.id).cloned().unwrap_or_else(|| e.meta.repo.clone());
                    // Install from wherever the pending update comes from (my GitHub by default).
                    let source = self
                        .updater
                        .pending_update(&e.meta.id, e.version.as_deref())
                        .map_or(crate::updater::UpdateSource::Mine, |(s, _)| s);
                    self.updater.update_app(&e.meta.id, &target_repo, &e.dir, source);
                    let msg = match (self.is_ko(), source) {
                        (true, crate::updater::UpdateSource::Upstream) => format!("{name} 원본 저장소의 새 버전으로 업데이트 중..."),
                        (true, _) => format!("{name} 최신 버전 다운로드 및 업데이트 진행 중..."),
                        (false, crate::updater::UpdateSource::Upstream) => format!("Updating {name} from the original repository..."),
                        (false, _) => format!("Updating {name} to latest version..."),
                    };
                    self.toast(msg, OK);
                }
            }
            Action::UpdateAll => {
                let mut targets: Vec<(String, String, PathBuf)> = Vec::new();
                for e in &self.entries {
                    if !self.can_update(e)
                        || self.runner.is_running(&e.meta.id)
                        || self.updater.is_updating(&e.meta.id)
                    {
                        continue;
                    }
                    // "Update all" applies the user's own releases; original-repository versions
                    // are installed one by one from the update center.
                    let has_update = self
                        .updater
                        .pending_update(&e.meta.id, e.version.as_deref())
                        .is_some_and(|(s, _)| s == crate::updater::UpdateSource::Mine);
                    if has_update {
                        let repo = self.state.custom_repos.get(&e.meta.id).cloned().unwrap_or_else(|| e.meta.repo.clone());
                        targets.push((e.meta.id.clone(), repo, e.dir.clone()));
                    }
                }

                if targets.is_empty() {
                    let msg = if self.is_ko() {
                        "모든 프로그램이 이미 최신 상태입니다."
                    } else {
                        "All programs are already up to date."
                    };
                    self.toast(msg, OK);
                } else {
                    let count = targets.len();
                    self.show_progress_modal = true;
                    for (id, repo, dir) in targets {
                        self.updater.update_app(&id, &repo, &dir, crate::updater::UpdateSource::Mine);
                    }
                    let msg = if self.is_ko() {
                        format!("{count}개 프로그램 일괄 업데이트 시작...")
                    } else {
                        format!("Started updating {count} apps...")
                    };
                    self.toast(msg, OK);
                }
            }
            Action::EditRepo(id) => {
                let cur = self.state.custom_repos.get(&id).cloned().unwrap_or_else(|| {
                    self.entries.iter().find(|e| e.meta.id == id).map(|e| e.meta.repo.clone()).unwrap_or_default()
                });
                self.repo_editor_input = cur;
                self.repo_editor_app = Some(id);
            }
            Action::ViewLicense(id) => self.show_license(&id),
            Action::RequestUninstall(i) => {
                if let Some(e) = self.entries.get(i) {
                    if self.runner.is_running(&e.meta.id) {
                        let name = e.meta.name();
                        let msg = if self.is_ko() {
                            format!("{name} 실행 중입니다. 먼저 프로그램을 종료한 뒤 삭제해주세요.")
                        } else {
                            format!("{name} is currently running. Please close it before uninstalling.")
                        };
                        self.toast(msg, ERR);
                    } else {
                        self.uninstall_confirm = Some(e.meta.id.clone());
                    }
                }
            }
            Action::ConfirmUninstall(id) => {
                self.uninstall_confirm = None;
                self.perform_uninstall(&id);
            }
            Action::Install(ids) => self.choose_locations(ids, false),
            Action::Relocate(i) => self.choose_locations(vec![self.entries[i].meta.id.clone()], true),
            Action::StudioLicense => self.show_studio_license(),
        }
    }
}
