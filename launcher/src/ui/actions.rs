//! User actions: launching apps, routing opened files and applying toolbar/menu actions.

#[allow(unused_imports)]
use super::*;

impl Launcher {

    /// Launches an independent instance (supports opening multiple windows of the same or different apps).
    pub(super) fn launch(&mut self, ctx: &egui::Context, idx: usize, file: Option<&Path>) {
        let (id, name, exe, repo, dir, save_dir) = {
            let e = &self.entries[idx];
            (e.meta.id.clone(), e.meta.name(), e.exe.clone(), e.meta.repo.clone(), e.dir.clone(), e.save_dir.clone())
        };
        let Some(exe) = exe else {
            // Remember the requested file too, so "open this file" survives the install.
            self.launch_after_install = Some((id.clone(), file.map(Path::to_path_buf)));
            // Reset batch counters only when nothing else is running, so progress starts at 0%.
            if !self.updater.has_active_updates() {
                self.updater.start_batch(1);
            }
            // Automatically trigger in-app download and installation then auto-run!
            if self.updater.update_app(&id, &repo, &dir, crate::updater::UpdateSource::Mine) {
                let msg = if self.is_ko() {
                    format!("{name} 실행을 위해 준비 중입니다. 완료 즉시 자동 실행됩니다...")
                } else {
                    format!("Preparing {name}... Will launch automatically when ready.")
                };
                self.toast(msg, OK);
                self.show_progress_modal = true;
            } else {
                let msg = if self.is_ko() {
                    format!("{name} 실행 준비가 이미 진행 중입니다.")
                } else {
                    format!("{name} preparation is already in progress.")
                };
                self.toast(msg, OK);
            }
            return;
        };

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
                        format!("{name} 실행 완료")
                    }
                } else {
                    if run_count > 1 {
                        format!("Opened new window for {name} ({run_count} running)")
                    } else {
                        format!("Launched {name}")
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
            !self.state.disabled_apps.contains(&e.meta.id)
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
                    format!(".{ext} 확장자를 열 수 있는 Craft 앱이 없습니다.")
                } else {
                    format!("No Craft app opens .{ext} files")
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
                self.entries = apps::scan(&self.registry, &self.apps_dir, &self.exe_dir, &self.saves_dir);
                self.refresh_status();
                let n = self.entries.len();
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
                let name = e.meta.name();
                if self.runner.is_running(&e.meta.id) {
                    let msg = if self.is_ko() {
                        format!("{name} 실행 중입니다. 프로그램을 종료한 후 업데이트를 진행해주세요.")
                    } else {
                        format!("{name} is currently running. Please close it before updating.")
                    };
                    self.toast(msg, ERR);
                } else if !self.updater.is_updating(&e.meta.id) {
                    if !self.updater.has_active_updates() {
                        self.updater.start_batch(1);
                    }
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
                    if self.state.disabled_apps.contains(&e.meta.id)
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
                    self.updater.start_batch(count);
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
            Action::ViewLicense(i) => {
                if let Some(e) = self.entries.get(i) {
                    let id = e.meta.id.clone();
                    let name = e.meta.name();
                    let lic_label = e.meta.license_label().to_string();
                    let repo = e.meta.repo.clone();
                    let text = self.load_license_text(&id, &lic_label, &e.dir);
                    self.license_modal = Some((name, lic_label, repo, text));
                }
            }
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
            Action::RestoreApp(i) => {
                self.perform_restore(i);
            }
        }
    }

    fn perform_uninstall(&mut self, id: &str) {
        let ko = self.is_ko();
        if self.runner.is_running(id) {
            let msg = if ko {
                "실행 중인 프로그램은 삭제할 수 없습니다. 종료 후 다시 시도해주세요."
            } else {
                "Cannot uninstall a running app. Please close it first."
            };
            self.toast(msg, ERR);
            return;
        }

        let name = self
            .entries
            .iter()
            .find(|e| e.meta.id == id)
            .map(|e| e.meta.name())
            .unwrap_or_else(|| id.to_string());

        // Collect only ArtCraft-owned app install directories (never SavedFiles, never system /Applications).
        let mut dirs_to_remove: Vec<PathBuf> = Vec::new();
        let primary = self.apps_dir.join(id);
        if primary.is_dir() {
            dirs_to_remove.push(primary);
        }
        #[cfg(target_os = "macos")]
        {
            if let Some(home) = std::env::var_os("HOME") {
                let user_app = PathBuf::from(home)
                    .join("Library/Application Support/ArtCraftStudio/apps")
                    .join(id);
                if user_app.is_dir() && !dirs_to_remove.contains(&user_app) {
                    dirs_to_remove.push(user_app);
                }
            }
            // Also remove from inside writable .app bundle Resources/apps/<id> if present
            let res_app = self.exe_dir.join("../Resources/apps").join(id);
            if res_app.is_dir() && !dirs_to_remove.contains(&res_app) {
                dirs_to_remove.push(res_app);
            }
        }
        if let Some(e) = self.entries.iter().find(|e| e.meta.id == id) {
            if e.dir.is_dir()
                && !e.is_custom_mod
                && e.dir.starts_with(&self.apps_dir)
                && !dirs_to_remove.contains(&e.dir)
            {
                dirs_to_remove.push(e.dir.clone());
            }
        }

        let mut deleted_any = false;
        let mut last_err: Option<String> = None;
        for d in dirs_to_remove {
            match std::fs::remove_dir_all(&d) {
                Ok(()) => {
                    apps::log(&format!("uninstalled app dir: {}", d.display()));
                    deleted_any = true;
                }
                Err(err) => {
                    apps::log(&format!("could not remove {}: {err}", d.display()));
                    last_err = Some(err.to_string());
                }
            }
        }

        self.state.disabled_apps.insert(id.to_string());
        self.state.save();
        self.saved_state = self.state.clone();

        // Rescan and refresh OS file associations for remaining active apps
        self.entries = apps::scan(&self.registry, &self.apps_dir, &self.exe_dir, &self.saves_dir);
        self.refresh_status();
        let active = self.active_entries();
        let _ = crate::assoc::unregister_all(&self.entries);
        let _ = crate::assoc::register_all(&active);

        let msg = if deleted_any {
            if ko {
                format!("{name} 삭제 및 업데이트 차단 완료 (SavedFiles 작업물은 유지됨)")
            } else {
                format!("Uninstalled & blocked {name} (SavedFiles preserved)")
            }
        } else if let Some(err) = last_err {
            if ko {
                format!("{name} 런처에서 숨김 및 업데이트 차단됨 (일부 폴더 권한 제한: {err})")
            } else {
                format!("{name} hidden & blocked from updates (folder removal skipped: {err})")
            }
        } else if ko {
            format!("{name} 런처에서 숨김 및 업데이트 차단 완료")
        } else {
            format!("{name} hidden and blocked from updates")
        };
        self.toast(msg, OK);
    }

    fn perform_restore(&mut self, i: usize) {
        let ko = self.is_ko();
        let Some((id, name, repo, dir, already_installed)) = self.entries.get(i).map(|e| {
            let repo = self
                .state
                .custom_repos
                .get(&e.meta.id)
                .cloned()
                .unwrap_or_else(|| e.meta.repo.clone());
            (e.meta.id.clone(), e.meta.name(), repo, e.dir.clone(), e.exe.is_some())
        }) else {
            return;
        };

        self.state.disabled_apps.remove(&id);
        self.state.save();
        self.saved_state = self.state.clone();

        if already_installed {
            let active = self.active_entries();
            let _ = crate::assoc::register_all(&active);
            let msg = if ko {
                format!("{name}을(를) 런처에 다시 추가했습니다.")
            } else {
                format!("Restored {name} to the launcher.")
            };
            self.toast(msg, OK);
            return;
        }

        // Determine writable install target directory (Windows: apps/<id>, macOS: Application Support/ArtCraftStudio/apps/<id>)
        #[cfg(target_os = "macos")]
        let target_dir = if let Some(home) = std::env::var_os("HOME") {
            let p = PathBuf::from(home)
                .join("Library/Application Support/ArtCraftStudio/apps")
                .join(&id);
            let _ = std::fs::create_dir_all(&p);
            p
        } else {
            dir
        };
        #[cfg(not(target_os = "macos"))]
        let target_dir = {
            let p = if dir.starts_with(&self.apps_dir) { dir } else { self.apps_dir.join(&id) };
            let _ = std::fs::create_dir_all(&p);
            p
        };

        if !self.updater.has_active_updates() {
            self.updater.start_batch(1);
        }
        self.show_progress_modal = true;
        self.updater
            .update_app(&id, &repo, &target_dir, crate::updater::UpdateSource::Mine);
        let msg = if ko {
            format!("{name} 다시 다운로드 및 설치를 시작합니다...")
        } else {
            format!("Downloading and reinstalling {name}...")
        };
        self.toast(msg, OK);
    }

    fn load_license_text(&self, id: &str, lic_label: &str, app_dir: &Path) -> String {
        let ko = self.is_ko();
        let mut out = String::new();
        let summary = if id == "solidcraft" {
            if ko {
                "• 코드 라이선스: MIT 또는 Apache-2.0 중 선택 가능 (개인·기업 상업적 사용/수정/재배포 허용)\n\
                 • 브랜드 라이선스(LICENSE-BRAND): SolidCraft 이름·로고·앱 아이콘·UI 아이콘 아트워크는 별도 브랜드 조항이 적용됩니다.\n\
                 • 재배포 시 원저작자 저작권 고지, LICENSE-MIT / LICENSE-APACHE / NOTICE 파일을 유지해야 합니다."
            } else {
                "• Code license: Dual-licensed under MIT OR Apache-2.0 (free for personal & commercial use).\n\
                 • Brand license (LICENSE-BRAND): SolidCraft name, logo, app icon, and UI icon artwork are covered separately.\n\
                 • Redistribution must retain copyright notices, LICENSE-MIT / LICENSE-APACHE, and NOTICE files."
            }
        } else if lic_label == "MIT" {
            if ko {
                "• 라이선스: MIT License (개인·기업 상업적 사용, 수정, 재배포 무료 허용)\n\
                 • 의무 사항: 복사·재배포 시 원저작자 저작권 표시와 MIT 라이선스 전문을 함께 포함해야 합니다."
            } else {
                "• License: MIT License (free for personal & commercial use, modification, and redistribution).\n\
                 • Condition: Include the copyright notice and MIT permission notice in all copies."
            }
        } else if ko {
            "• 라이선스: MIT OR Apache-2.0 듀얼 라이선스 (둘 중 하나를 선택해 적용 가능)\n\
             • 개인·기업 상업적 사용, 수정, 재배포가 모두 무료로 허용되며 Apache-2.0은 명시적 특허 라이선스를 포함합니다.\n\
             • 재배포 시 저작권 표시, LICENSE 전문 및 NOTICE 파일을 함께 포함해야 합니다."
        } else {
            "• License: Dual-licensed under MIT OR Apache-2.0 (at your option).\n\
             • Free for personal & commercial use, modification, and redistribution; Apache-2.0 includes an explicit patent grant.\n\
             • Retain copyright notices, LICENSE files, and NOTICE when redistributing."
        };
        out.push_str(summary);
        out.push_str("\n\n");

        let lic_dirs = [
            self.exe_dir.join("LICENSES"),
            self.exe_dir.join("../Resources/LICENSES"),
            self.exe_dir.join("licenses"),
        ];
        let mut sections: Vec<(String, String)> = Vec::new();
        let candidates = ["LICENSE-MIT", "LICENSE-APACHE", "LICENSE-BRAND", "LICENSE", "NOTICE"];
        for fname in candidates {
            let mut found: Option<String> = None;
            let p1 = app_dir.join(fname);
            if p1.is_file() {
                found = std::fs::read_to_string(&p1).ok();
            }
            if found.is_none() {
                for ld in &lic_dirs {
                    let p2 = ld.join(format!("{id}-{fname}"));
                    if p2.is_file() {
                        found = std::fs::read_to_string(&p2).ok();
                        break;
                    }
                }
            }
            if let Some(content) = found {
                let trimmed = content.trim();
                if !trimmed.is_empty() {
                    sections.push((fname.to_string(), trimmed.to_string()));
                }
            }
        }

        if sections.is_empty() {
            if ko {
                out.push_str("(로컬 앱 폴더에서 라이선스 원문 파일을 찾지 못했습니다. 아래 'GitHub 저장소 열기' 버튼으로 원본 저장소의 LICENSE 파일을 확인하세요.)");
            } else {
                out.push_str("(No local LICENSE file found in the app directory. Click 'Open GitHub Repo' below to view the upstream LICENSE.)");
            }
        } else {
            for (title, body) in sections {
                out.push_str(&format!("==================== {title} ====================\n{body}\n\n"));
            }
        }
        out
    }
}
