//! Repository editor for per-app overrides.

use super::*;

impl Launcher {
    pub(super) fn repo_editor_window(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let Some(app_id) = self.repo_editor_app.clone() else { return };
        let ko = self.is_ko();
        let app_meta = self.entries.iter().find(|e| e.meta.id == app_id).map(|e| e.meta.clone());
        let app_name = app_meta.as_ref().map(|m| m.name()).unwrap_or_else(|| app_id.clone());
        let default_repo = app_meta.as_ref().map(|m| m.repo.clone()).unwrap_or_default();

        let mut open = true;
        let title = if ko {
            format!("🔗 {app_name} - 내 깃허브 저장소(포크) 연동")
        } else {
            format!("🔗 Link My GitHub Repository - {app_name}")
        };

        egui::Window::new(RichText::new(title).font(mono(11.5_f32)))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(500.0_f32)
            .anchor(Align2::CENTER_CENTER, vec2(0.0_f32, 0.0_f32))
            .frame(Frame::window(&ctx.style()).inner_margin(Margin::same(16)))
            .show(ctx, |ui| {
                ui.set_width(500.0_f32);

                let guide = if ko {
                    "프로그램 소스를 직접 수정/빌드하여 본인 깃허브 저장소(Releases)에 올리면,\n\
                     런처가 내 깃허브의 최신 버전을 자동으로 감지하여 원클릭 덮어쓰기 업데이트를 지원합니다."
                } else {
                    "Link your own GitHub fork/repository. When you push new releases to GitHub,\n\
                     ArtCraft Launcher automatically detects your new version and replaces the binary in-place."
                };
                ui.label(RichText::new(guide).size(11.5_f32).color(MUTED));
                ui.add_space(10.0_f32);

                ui.horizontal(|ui| {
                    ui.label(RichText::new(if ko { "기본 공식 저장소:" } else { "Official repo:" }).font(mono(10.0_f32)).color(DIM));
                    ui.label(RichText::new(&default_repo).font(mono(10.0_f32)).color(Color32::from_rgb(0xA0, 0xA0, 0xBC)));
                });

                ui.add_space(8.0_f32);
                ui.label(RichText::new(if ko { "내 깃허브 저장소 주소 (URL 또는 owner/repo):" } else { "My GitHub repository URL or owner/repo:" }).font(mono(10.5_f32)).strong().color(Color32::from_rgb(0x6A, 0xC4, 0xFF)));
                ui.add_space(3.0_f32);

                ui.add(
                    TextEdit::singleline(&mut self.repo_editor_input)
                        .desired_width(ui.available_width())
                        .hint_text("예: https://github.com/myname/cutcraft 또는 myname/cutcraft")
                        .font(mono(11.0_f32)),
                );

                ui.add_space(14.0_f32);
                ui.separator();
                ui.add_space(10.0_f32);

                ui.horizontal(|ui| {
                    let save_lbl = if ko { "✔ 저장 및 버전 감지" } else { "✔ Save & Check" };
                    let save_btn = egui::Button::new(RichText::new(save_lbl).font(mono(11.0_f32)).strong().color(Color32::from_rgb(0x10, 0x18, 0x20)))
                        .fill(Color32::from_rgb(0x50, 0xFA, 0x9E))
                        .corner_radius(R_MD);
                    if ui.add(save_btn).clicked() {
                        let clean = self.repo_editor_input.trim().to_string();
                        if clean.is_empty() {
                            self.state.custom_repos.remove(&app_id);
                            self.toast(if ko { "저장소 연동이 해제되었습니다." } else { "Custom repo removed." }, MUTED);
                        } else {
                            self.state.custom_repos.insert(app_id.clone(), clean);
                            self.toast(if ko { "내 깃허브 저장소를 등록했습니다. 최신 버전을 감지합니다." } else { "Linked custom repo. Checking releases..." }, OK);
                        }
                        self.state.save();
                        self.repo_editor_app = None;
                        actions.push(Action::CheckUpdates);
                    }

                    if self.state.custom_repos.contains_key(&app_id) {
                        let reset_lbl = if ko { "↺ 공식 저장소로 초기화" } else { "Reset to Official" };
                        if ui.button(reset_lbl).clicked() {
                            self.state.custom_repos.remove(&app_id);
                            self.state.save();
                            self.repo_editor_app = None;
                            actions.push(Action::CheckUpdates);
                            self.toast(if ko { "공식 저장소로 초기화되었습니다." } else { "Reset to official repo." }, MUTED);
                        }
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let cancel_lbl = if ko { "취소" } else { "Cancel" };
                        if ui.button(cancel_lbl).clicked() {
                            self.repo_editor_app = None;
                        }
                    });
                });
            });

        if !open {
            self.repo_editor_app = None;
        }
    }
}
