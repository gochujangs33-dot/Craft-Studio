//! Uninstall, update blocking and restoration of individual apps.

use super::*;

impl Launcher {
    pub(super) fn perform_uninstall(&mut self, id: &str) {
        let ko = self.is_ko();
        let Some(entry) = self.entries.iter().find(|e| e.meta.id == id) else { return };
        if self.is_disabled(id) {
            return;
        }
        if self.updater.is_updating(id) || self.studio.busy_for(id) {
            self.toast(if ko {
                "설치 또는 업데이트가 끝난 뒤 삭제해주세요."
            } else {
                "Wait for installation or update to finish before removing this app."
            }, ERR);
            return;
        }
        if self.runner.is_running(id) {
            let msg = if ko {
                "실행 중인 프로그램은 삭제할 수 없습니다. 종료 후 다시 시도해주세요."
            } else {
                "Cannot uninstall a running app. Please close it first."
            };
            self.toast(msg, ERR);
            return;
        }

        let name = entry.meta.name();

        // Collect only ArtCraft-owned app install directories (never SavedFiles, never system /Applications).
        let mut dirs_to_remove: Vec<PathBuf> = Vec::new();
        let primary = self.state.install_roots.get(id).unwrap_or(&self.apps_dir).join(id);
        if self.state.install_roots.contains_key(id) && !apps::owned_install(&primary, id) {
            self.toast(if ko { "설치 드라이브와 폴더를 확인하세요." } else { "Check the install drive and folder." }, ERR);
            return;
        }
        if primary.is_dir() {
            dirs_to_remove.push(primary);
        }
        if dirs_to_remove.iter().any(|dir| {
            !apps::is_removable_app_dir(dir, id, &self.saves_dir, &self.custom_apps_dir)
                || apps::overlaps(dir, &self.ai_root())
                || self.entries.iter().any(|e| e.meta.id != id && apps::overlaps(dir, &e.dir))
        }) {
            self.toast(if ko {
                "앱 폴더 경로를 확인할 수 없거나 작업·수정본 폴더와 겹쳐 삭제하지 않았습니다."
            } else {
                "Removal cancelled. The app path could not be verified or overlaps saved files or custom apps."
            }, ERR);
            return;
        }

        // macOS reads the bundle ID from Info.plist, which disappears on removal.
        // Limit changes to this app's associations and keep test profiles isolated.
        if !cfg!(test) && entry.exe.is_some() && !entry.meta.managed_by_launcher() {
            let _ = crate::assoc::unregister_all(std::slice::from_ref(entry));
        }
        let mut deleted_any = false;
        let mut last_err: Option<String> = None;
        for d in dirs_to_remove {
            let removal = if id == crate::cardcraft::ID {
                crate::cardcraft::uninstall(&d)
            } else {
                std::fs::remove_dir_all(&d)
            };
            match removal {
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

        self.state.web_shortcuts.remove(id);
        self.state.disabled_apps.insert(id.to_string());
        self.state.save();
        self.saved_state = self.state.clone();

        // Rescan and refresh OS file associations for remaining active apps
        self.entries = apps::scan(&self.registry, &self.apps_dir, &self.exe_dir, &self.saves_dir, &self.state.install_roots);
        self.refresh_status();
        if !cfg!(test) {
            let _ = crate::assoc::register_all(&self.active_entries());
        }

        let msg = if let Some(err) = last_err {
            let msg = if ko {
                format!("{name} 숨김 및 업데이트 차단됨. 일부 파일을 삭제하지 못했습니다: {err}")
            } else {
                format!("{name} hidden and blocked. Some files could not be removed: {err}")
            };
            self.toast(msg, ERR);
            return;
        } else if deleted_any {
            if ko {
                format!("{name} 삭제 및 업데이트 차단 완료 (SavedFiles 작업물은 유지됨)")
            } else {
                format!("Uninstalled & blocked {name} (SavedFiles preserved)")
            }
        } else if ko {
            format!("{name} 런처에서 숨김 및 업데이트 차단 완료")
        } else {
            format!("{name} hidden and blocked from updates")
        };
        self.toast(msg, OK);
    }

    pub(super) fn uninstall_confirm_window(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let Some(target_id) = self.uninstall_confirm.clone() else {
            return;
        };
        let ko = self.is_ko();
        let (name, size_str) = self
            .entries
            .iter()
            .find(|e| e.meta.id == target_id)
            .map(|e| {
                let sz = if e.size_bytes > 0 {
                    apps::fmt_size(e.size_bytes)
                } else {
                    "—".to_string()
                };
                (e.meta.name(), sz)
            })
            .unwrap_or_else(|| (target_id.clone(), "—".to_string()));

        let mut open = true;
        let title = if ko {
            format!("🗑  {name} 삭제 및 업데이트 차단")
        } else {
            format!("🗑  Uninstall & Block {name}")
        };
        egui::Window::new(title)
            .id(Id::new("uninstall_confirm_modal"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .fixed_size(vec2(440.0_f32, 210.0_f32))
            .anchor(Align2::CENTER_CENTER, vec2(0.0_f32, 0.0_f32))
            .frame(
                Frame::window(&ctx.style())
                    .fill(PANEL)
                    .stroke(Stroke::new(1.0_f32, ERR.gamma_multiply(0.5_f32)))
                    .corner_radius(R_LG)
                    .inner_margin(Margin::same(18)),
            )
            .show(ctx, |ui| {
                let body = if ko {
                    format!(
                        "{name} ({size_str}) 프로그램 파일을 삭제하고 런처 목록과 자동 업데이트에서 차단합니다.\n\n\
                         • 작업 파일 폴더(SavedFiles)는 삭제되지 않고 안전하게 유지됩니다.\n\
                         • 나중에 필요할 때 [미설치 앱]에서 '다시 설치'로 언제든 복원할 수 있습니다."
                    )
                } else {
                    format!(
                        "Remove {name} ({size_str}) from disk and block it from the launcher and automatic updates.\n\n\
                         • Your project files in SavedFiles are never deleted.\n\
                         • You can reinstall and restore it anytime from Not installed."
                    )
                };
                ui.label(RichText::new(body).size(12.5_f32).color(INK));
                ui.add_space(16.0_f32);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let del_btn = if ko { "삭제 및 차단" } else { "Uninstall & Block" };
                        if primary_button(ui, del_btn, ERR, vec2(124.0_f32, 34.0_f32)).clicked() {
                            actions.push(Action::ConfirmUninstall(target_id.clone()));
                        }
                        let cancel_btn = if ko { "취소" } else { "Cancel" };
                        if secondary_button(ui, cancel_btn, vec2(76.0_f32, 34.0_f32)).clicked() {
                            self.uninstall_confirm = None;
                        }
                    });
                });
            });
        if !open {
            self.uninstall_confirm = None;
        }
    }
}
