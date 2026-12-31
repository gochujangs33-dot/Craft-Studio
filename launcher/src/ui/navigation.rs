//! Sidebar navigation and bottom status bar.

use super::*;

impl Launcher {
    /// Left navigation rail: brand, primary pages, update center, settings and quick utilities.
    pub(super) fn sidebar(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let ko = self.is_ko();
        egui::SidePanel::left("sidebar")
            .exact_width(228.0_f32)
            .resizable(false)
            .frame(Frame::new().fill(SIDEBAR).stroke(Stroke::new(1.0_f32, LINE)).inner_margin(Margin { left: 14, right: 14, top: 20, bottom: 14 }))
            .show(ctx, |ui| {
                // Brand
                ui.horizontal(|ui| {
                    ui.add_space(6.0_f32);
                    if let Some(l) = &self.logo {
                        let s = l.size_vec2();
                        let h = 14.0_f32;
                        ui.image((l.id(), vec2(s.x * h / s.y, h)));
                    }
                });
                ui.add_space(2.0_f32);
                ui.horizontal(|ui| {
                    ui.add_space(6.0_f32);
                    ui.label(RichText::new(format!("Studio  v{}", env!("CARGO_PKG_VERSION"))).size(11.0_f32).color(DIM));
                });
                ui.add_space(22.0_f32);

                let section = |ui: &mut egui::Ui, t: &str| {
                    ui.horizontal(|ui| {
                        ui.add_space(8.0_f32);
                        ui.label(RichText::new(t).size(11.0_f32).color(DIM));
                    });
                    ui.add_space(2.0_f32);
                };

                section(ui, if ko { "탐색" } else { "BROWSE" });
                let running = self.entries.iter().filter(|e| e.status == Status::Running).count();
                let installed = self.installed_count();
                let pages = [
                    (Tab::Launcher, Filter::All, "▦", if ko { "설치된 앱" } else { "Installed" }, Some(installed)),
                    (Tab::Available, Filter::All, "↓", if ko { "미설치 앱" } else { "Not installed" }, Some(self.entries.len() - installed)),
                    (Tab::Launcher, Filter::Running, "▶", if ko { "실행 중" } else { "Running" }, Some(running)),
                    (Tab::Models, Filter::All, "◫", if ko { "AI 모델 관리" } else { "AI Models" }, None),
                    (Tab::Licenses, Filter::All, "◈", if ko { "라이선스" } else { "Licenses" }, None),
                ];
                for (tab, filter, icon, label, badge) in pages {
                    let active = self.tab == tab && (self.filter == Filter::Running) == (filter == Filter::Running);
                    if nav_item(ui, icon, label, active, badge).clicked() {
                        self.tab = tab;
                        self.filter = filter;
                        self.search.clear();
                    }
                }

                ui.add_space(16.0_f32);
                section(ui, if ko { "관리" } else { "MANAGE" });
                let upd_count = self.available_update_count();
                let upd_lbl = if self.updater.has_active_updates() && !self.installs.running() {
                    if ko { "업데이트 진행 중" } else { "Updating..." }
                } else if ko {
                    "업데이트 센터"
                } else {
                    "Update Center"
                };
                if nav_item(ui, "⟲", upd_lbl, self.show_updates, Some(upd_count)).clicked() {
                    self.show_updates = !self.show_updates;
                }
                if nav_item(ui, "⚙", if ko { "환경설정" } else { "Settings" }, self.show_settings, None).clicked() {
                    self.show_settings = !self.show_settings;
                }
                if nav_item(ui, "🗁", if ko { "작업 저장 폴더" } else { "Saved Files" }, false, None)
                    .on_hover_text(self.saves_dir.display().to_string())
                    .clicked()
                {
                    actions.push(Action::Folder(self.saves_dir.clone()));
                }

                // Bottom: language switch
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    let current = if ko { 0 } else { 1 };
                    ui.horizontal(|ui| {
                        if let Some(i) = segmented(ui, &["한국어", "English"], current) {
                            if i != current {
                                self.state.language = if i == 0 { "ko".to_string() } else { "en".to_string() };
                                let msg = if self.is_ko() { "언어를 한국어로 변경했습니다." } else { "Language switched to English." };
                                self.toast(msg, OK);
                            }
                        }
                    });
                    ui.add_space(4.0_f32);
                    ui.label(RichText::new(if ko { "언어" } else { "Language" }).size(11.0_f32).color(DIM));
                });
            });
    }

    pub(super) fn status_bar(&self, ctx: &egui::Context) {
        let ko = self.is_ko();
        let running = self.entries.iter().filter(|e| e.status == Status::Running).count();
        egui::TopBottomPanel::bottom("status")
            .exact_height(28.0_f32)
            .frame(Frame::new().fill(BG).stroke(Stroke::new(1.0_f32, LINE)).inner_margin(Margin::symmetric(20, 0)))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let (dot, _) = ui.allocate_exact_size(vec2(8.0_f32, 8.0_f32), Sense::hover());
                    ui.painter().circle_filled(dot.center(), 3.5_f32, if running > 0 { OK } else { DIM });
                    let active_count = self.installed_count();
                    let status_str = if ko {
                        format!("설치 {} / {}  ·  실행 중 {}", active_count, self.entries.len(), running)
                    } else {
                        format!("{} / {} installed  ·  {} running", active_count, self.entries.len(), running)
                    };
                    ui.label(RichText::new(status_str).size(11.5_f32).color(MUTED));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(self.saves_dir.display().to_string()).font(mono(10.5_f32)).color(DIM));
                        ui.label(RichText::new(if ko { "저장 위치" } else { "Saved to" }).size(11.0_f32).color(DIM));
                    });
                });
            });
    }
}
