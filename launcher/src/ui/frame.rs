//! Per-frame update loop (eframe::App): event polling and repaint scheduling.

#[allow(unused_imports)]
use super::*;

impl eframe::App for Launcher {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.updater.is_checking {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if self.self_updating || self.launcher_check_pending {
            ctx.request_repaint_after(Duration::from_millis(250));
        }

        // Launcher self-update events
        while let Ok(ev) = self.self_update_rx.try_recv() {
            match ev {
                SelfUpdateEvent::Checked { release, manual } => {
                    self.launcher_check_pending = false;
                    let ko = self.is_ko();
                    match &release {
                        Some(rel) if self.launcher_release.as_ref() != Some(rel) => {
                            let msg = if ko {
                                format!("⚡ 내 깃허브에 런처 새 버전 v{}이 있습니다. [런처 업데이트]를 눌러 업데이트해주세요.", rel.version)
                            } else {
                                format!("⚡ Launcher v{} is on my GitHub. Press [Update launcher] to update.", rel.version)
                            };
                            self.toast(msg, WARN);
                        }
                        None if manual => {
                            let msg = if ko {
                                format!("런처는 최신 버전입니다 (v{}).", crate::self_update::CURRENT_VERSION)
                            } else {
                                format!("The launcher is up to date (v{}).", crate::self_update::CURRENT_VERSION)
                            };
                            self.toast(msg, MUTED);
                        }
                        _ => {}
                    }
                    self.launcher_release = release;
                }
                SelfUpdateEvent::Applied(Ok(target)) => {
                    self.state.save();
                    match crate::self_update::relaunch(&target) {
                        Ok(()) => std::process::exit(0),
                        Err(e) => {
                            self.self_updating = false;
                            let msg = if self.is_ko() {
                                format!("런처를 업데이트했지만 다시 시작하지 못했습니다: {e}. 런처를 직접 다시 실행해주세요.")
                            } else {
                                format!("The launcher was updated but could not restart: {e}. Please start it again.")
                            };
                            self.toast(msg, ERR);
                        }
                    }
                }
                SelfUpdateEvent::Applied(Err(e)) => {
                    self.self_updating = false;
                    let msg = if self.is_ko() { format!("런처 업데이트 실패: {e}") } else { format!("Launcher update failed: {e}") };
                    self.toast(msg, ERR);
                }
            }
        }

        // Poll background updater events
        for (app_id, success, msg) in self.updater.poll_events() {
            if app_id == "__check_all__" {
                let was_manual = self.manual_check_requested;
                let with_upstream = self.upstream_check_requested;
                self.manual_check_requested = false;
                self.upstream_check_requested = false;

                // Dynamically reload synced registry so new cards added on GitHub appear immediately!
                self.registry = apps::load_registry(&self.exe_dir);
                self.entries = apps::scan(&self.registry, &self.apps_dir, &self.exe_dir, &self.saves_dir);
                self.refresh_status();

                // My GitHub: always announced, asking the user to update.
                let count = self.available_update_count();
                // Original repositories: only reported for a check started in the update center.
                let upstream_count = if with_upstream {
                    self.update_count(crate::updater::UpdateSource::Upstream)
                } else {
                    0
                };
                if count > 0 {
                    let alert = if self.is_ko() {
                        format!("⚡ 내 깃허브에 새 업데이트 {count}개가 있습니다. 업데이트 센터에서 업데이트해주세요.")
                    } else {
                        format!("⚡ {count} update(s) on my GitHub. Please update from the Update Center.")
                    };
                    self.toast(alert, Color32::from_rgb(0xF5, 0xC0, 0x40));
                }
                if upstream_count > 0 {
                    let note = if self.is_ko() {
                        format!("원본 저장소에 새 버전 {upstream_count}개가 있습니다. 업데이트 센터 목록에서 확인하세요.")
                    } else {
                        format!("{upstream_count} newer version(s) in the original repositories. See the Update Center list.")
                    };
                    self.toast(note, BRAND);
                }
                if count == 0 && upstream_count == 0 && was_manual {
                    if success {
                        let ok_msg = if self.is_ko() {
                            "✔ 모든 프로그램이 최신 버전입니다. (확인 완료)"
                        } else {
                            "✔ All programs are completely up to date. (Verified)"
                        };
                        self.toast(ok_msg, OK);
                    } else {
                        let err_msg = if self.is_ko() {
                            "⚠ 최신 버전 정보를 확인하지 못했습니다. 네트워크 연결을 확인해주세요."
                        } else {
                            "⚠ Failed to fetch version info. Please check your network connection."
                        };
                        self.toast(err_msg, ERR);
                    }
                }
            } else {
                let color = if success { OK } else { ERR };
                self.toast(msg, color);
                if success {
                    self.entries = apps::scan(&self.registry, &self.apps_dir, &self.exe_dir, &self.saves_dir);
                    self.refresh_status();
                    let active = self.active_entries();
                    let _ = crate::assoc::register_all(&active);
                    if let Some(e) = self.entries.iter().find(|e| e.meta.id == app_id) {
                        let cur_v = e.version.clone().unwrap_or_else(|| {
                            self.updater.latest_version(&app_id).unwrap_or_default()
                        });
                        self.updater.mark_updated(&app_id, &cur_v);
                    }
                    if self.launch_after_install.as_ref().is_some_and(|(id, _)| *id == app_id) {
                        let pending_file = self.launch_after_install.take().and_then(|(_, f)| f);
                        if let Some(pos) = self.entries.iter().position(|e| e.meta.id == app_id) {
                            if self.entries[pos].exe.is_some() {
                                self.launch(ctx, pos, pending_file.as_deref());
                            } else {
                                // The update script succeeded but no launchable binary was found:
                                // calling launch() here would start another install, looping forever.
                                let name = self.entries[pos].meta.name();
                                let msg = if self.is_ko() {
                                    format!("{name} 설치는 끝났지만 실행 파일을 찾지 못했습니다. 앱 폴더를 확인해주세요.")
                                } else {
                                    format!("{name} was installed, but no executable was found. Check the app folder.")
                                };
                                self.toast(msg, ERR);
                            }
                        }
                    }
                } else if self.launch_after_install.as_ref().is_some_and(|(id, _)| *id == app_id) {
                    self.launch_after_install = None;
                }
            }
        }

        if self.last_poll.elapsed() > Duration::from_millis(500) {
            self.refresh_status();
            self.last_poll = Instant::now();
        }
        // Fast repaints only while something animates. Docked assistants schedule their own
        // fast repaints below, and only while their app window is actually running.
        if self.updater.has_active_updates() || self.show_progress_modal {
            ctx.request_repaint_after(Duration::from_millis(50));
        } else {
            ctx.request_repaint_after(Duration::from_millis(800));
        }

        let mut files = std::mem::take(&mut self.pending_files);
        files.extend(ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect::<Vec<_>>()));
        for f in files {
            self.open_file(ctx, &f);
        }

        let mut actions = Vec::new();
        self.sidebar(ctx, &mut actions);
        self.status_bar(ctx);
        egui::CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(Margin { left: 28, right: 28, top: 22, bottom: 8 }))
            .show(ctx, |ui| match self.tab {
                Tab::Launcher => self.launcher_view(ui, &mut actions),
                Tab::Suite => self.suite_view(ui, &mut actions),
            });
        self.updates_window(ctx, &mut actions);
        self.settings_window(ctx, &mut actions);
        self.repo_editor_window(ctx, &mut actions);
        self.license_viewer_window(ctx, &mut actions);
        self.uninstall_confirm_window(ctx, &mut actions);
        self.progress_modal(ctx);
        self.drop_overlay(ctx);
        self.toasts_ui(ctx);

        for a in actions {
            self.apply_action(ctx, a);
        }
        if self.state != self.saved_state {
            self.state.save();
            self.saved_state = self.state.clone();
        }
    }
}
