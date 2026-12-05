//! Per-frame update loop (eframe::App): event polling, repaint scheduling and companions.

#[allow(unused_imports)]
use super::*;

impl eframe::App for Launcher {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.updater.is_checking {
            ctx.request_repaint_after(Duration::from_millis(100));
        }

        // Poll background updater events
        for (app_id, success, msg) in self.updater.poll_events() {
            if app_id == "__check_all__" {
                let was_manual = self.manual_check_requested;
                self.manual_check_requested = false;

                // Dynamically reload synced registry so new cards added on GitHub appear immediately!
                self.registry = apps::load_registry(&self.exe_dir);
                self.entries = apps::scan(&self.registry, &self.apps_dir, &self.exe_dir, &self.saves_dir);
                self.refresh_status();

                let count = self.available_update_count();
                if count > 0 {
                    let alert = if self.is_ko() {
                        format!("💡 {count}개 프로그램의 새로운 업데이트가 감지되었습니다! [🔄 업데이트]를 확인하세요.")
                    } else {
                        format!("💡 {count} update(s) detected! Check [🔄 UPDATE].")
                    };
                    self.toast(alert, Color32::from_rgb(0xF5, 0xC0, 0x40));
                } else if was_manual {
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
        self.progress_modal(ctx);
        self.drop_overlay(ctx);
        self.toasts_ui(ctx);

        // Render SolidCraft-style Assistant (Ctrl+Shift+A / Toolbar AI button / View -> Assistant) inside running apps
        let mut companion_actions = Vec::new();
        let temp_dir = std::env::temp_dir().join("ArtCraftCompanion");
        let mut any_companion_active = false;
        let mut any_companion_waiting = false;
        let hotkey_ctrl_shift_a = crate::apps::check_ctrl_shift_a_edge();
        let mut state_dirty = false;

        for (app_id, companion) in self.companions.iter_mut() {
            if app_id.eq_ignore_ascii_case("solidcraft") || app_id.eq_ignore_ascii_case("craft-anything") {
                continue;
            }
            if !companion.is_open {
                continue;
            }
            let pids = self.runner.pids(app_id);
            let app_name = self
                .entries
                .iter()
                .find(|e| &e.meta.id == app_id)
                .map(|e| e.meta.name().to_string())
                .unwrap_or_else(|| app_id.clone());

            let win_info = crate::apps::get_app_window_info(&pids, &app_name);
            let is_running = !pids.is_empty() || win_info.is_some();
            if !is_running {
                // Assistant is open but its app has no window yet (or was closed): poll slowly.
                any_companion_waiting = true;
                continue;
            }
            any_companion_active = true;

            // Toggle Assistant panel when user presses Ctrl + Shift + A inside the active app
            if hotkey_ctrl_shift_a {
                if let Some((target_hwnd, _)) = win_info {
                    if crate::apps::is_specific_app_foreground(target_hwnd, &app_name, &pids) {
                        companion.is_minimized = !companion.is_minimized;
                        companion.show_view_menu = false;
                    }
                }
            }

            if companion.api_key.is_empty() && !self.state.gemini_api_key.is_empty() {
                companion.api_key = self.state.gemini_api_key.clone();
            }

            let prev_key = companion.api_key.clone();
            let prev_prov = companion.provider.to_u8();

            let mut action = None;
            companion.render_for_app(
                ctx,
                app_id,
                &app_name,
                &pids,
                &self.entries,
                &self.saves_dir,
                &temp_dir,
                &mut action,
                win_info,
            );

            if companion.api_key != prev_key {
                self.state.gemini_api_key = companion.api_key.clone();
                state_dirty = true;
            }
            if companion.provider.to_u8() != prev_prov {
                self.state.ai_provider = companion.provider.to_u8();
                state_dirty = true;
            }

            if let Some((target, file_path)) = action {
                companion_actions.push((target, file_path));
            }
        }
        if state_dirty {
            self.state.save();
        }
        if any_companion_active {
            ctx.request_repaint_after(Duration::from_millis(50));
        } else if any_companion_waiting {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
        for (target, file_path) in companion_actions {
            let pids = self.runner.pids(&target);
            let app_name = self
                .entries
                .iter()
                .find(|e| e.meta.id == target)
                .map(|e| e.meta.name().to_string())
                .unwrap_or_else(|| target.clone());

            let is_running = !pids.is_empty() || crate::apps::get_app_window_info(&pids, &app_name).is_some();
            if is_running {
                // Apply directly to the currently running window; never spawn a new window
                crate::apps::open_file_in_running_app(&target, &file_path, &pids, &app_name);
                continue;
            }

            if let Some(pos) = self.entries.iter().position(|e| e.meta.id == target) {
                self.launch(ctx, pos, Some(&file_path));
            }
        }

        for a in actions {
            self.apply_action(ctx, a);
        }
        if self.state != self.saved_state {
            self.state.save();
            self.saved_state = self.state.clone();
        }
    }
}
