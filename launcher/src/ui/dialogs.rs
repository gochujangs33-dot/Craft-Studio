//! Update center and release source selection.

use super::*;

impl Launcher {
    pub(super) fn updates_window(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let ko = self.is_ko();
        let mut open = self.show_updates;
        let title = if ko {
            "🔄 소프트웨어 통합 업데이트 관리자"
        } else {
            "🔄 SOFTWARE UPDATE CENTER"
        };

        egui::Window::new(RichText::new(title).font(mono(11.5_f32)))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(700.0_f32)
            .anchor(Align2::CENTER_CENTER, vec2(0.0_f32, 0.0_f32))
            .frame(Frame::window(&ctx.style()).inner_margin(Margin::same(18)))
            .show(ctx, |ui| {
                ui.set_max_width(720.0_f32);
                let desc = if ko {
                    "동일 위치 안전 교체(In-place Replace) 방식으로 최신 버전으로 교체합니다. \
                     사용자가 작업한 파일(SavedFiles)과 개인 설정은 100% 안전하게 유지됩니다."
                } else {
                    "In-place replacements update apps safely to latest releases. \
                     Your projects and files in SavedFiles are 100% preserved."
                };
                ui.label(RichText::new(desc).size(12.0_f32).color(MUTED));
                ui.add_space(10.0_f32);

                if self.launcher_update_banner(ui, actions) {
                    ui.add_space(8.0_f32);
                }

                let upd_count = self.available_update_count();
                let is_upd_all = self.updater.has_active_updates();

                // Top Smart Banner & Bulk Action Bar
                if upd_count > 0 {
                    Frame::new()
                        .fill(Color32::from_rgb(0x2A, 0x1F, 0x0A))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0xD4, 0x90, 0x1A)))
                        .corner_radius(6.0_f32)
                        .inner_margin(Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("⚡").size(18.0_f32));
                                let sum_txt = if ko {
                                    format!("새로운 업데이트 {upd_count}개가 발견되었습니다! 아래 버튼으로 한 번에 적용할 수 있습니다.")
                                } else {
                                    format!("{upd_count} update(s) ready to install. Update all with one click.")
                                };
                                ui.label(RichText::new(sum_txt).font(mono(11.0_f32)).color(Color32::from_rgb(0xF5, 0xC0, 0x40)));

                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let all_lbl = if is_upd_all {
                                        if ko { "⏳ 일괄 업데이트 중...".to_string() } else { "⏳ Updating...".to_string() }
                                    } else if ko {
                                        format!("⚡ 전체 일괄 업데이트 ({upd_count})")
                                    } else {
                                        format!("⚡ Update All ({upd_count})")
                                    };
                                    let btn = egui::Button::new(RichText::new(all_lbl).font(mono(11.0_f32)).strong().color(Color32::from_rgb(0x18, 0x12, 0x05)))
                                        .fill(Color32::from_rgb(0xF5, 0xC0, 0x40))
                                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0xFF, 0xD4, 0x60)))
                                        .corner_radius(R_MD);
                                    if ui.add_enabled(!is_upd_all, btn).clicked() {
                                        actions.push(Action::UpdateAll);
                                    }
                                });
                            });
                        });
                } else {
                    Frame::new()
                        .fill(Color32::from_rgb(0x0C, 0x22, 0x16))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x1E, 0x54, 0x38)))
                        .corner_radius(6.0_f32)
                        .inner_margin(Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("✔").size(16.0_f32).color(OK));
                                let all_ok = if ko {
                                    "모든 프로그램이 최신 상태로 유지되고 있습니다. 일일이 확인할 필요가 없습니다."
                                } else {
                                    "All programs are completely up to date. No manual action required."
                                };
                                ui.label(RichText::new(all_ok).font(mono(11.0_f32)).color(Color32::from_rgb(0xA0, 0xE8, 0xC0)));
                            });
                        });
                }

                ui.add_space(8.0_f32);
                ui.horizontal(|ui| {
                    let chk_lbl = if self.updater.is_checking {
                        if ko { "⏳ 최신 정보 확인 중..." } else { "⏳ Checking for updates..." }
                    } else if ko {
                        "🔄 버전 확인 (내 깃허브 + 원본 저장소)"
                    } else {
                        "🔄 Check Versions (My GitHub + Original)"
                    };
                    if ui.add_enabled(!self.updater.is_checking, egui::Button::new(RichText::new(chk_lbl).font(mono(10.0_f32)))).clicked() {
                        actions.push(Action::CheckAllSources);
                    }
                    let upstream_count = self.update_count(crate::updater::UpdateSource::Upstream);
                    if upstream_count > 0 {
                        let note = if ko {
                            format!("원본 저장소 새 버전 {upstream_count}개 · 아래에서 개별 업데이트")
                        } else {
                            format!("{upstream_count} newer in original repos · update individually below")
                        };
                        ui.label(RichText::new(note).font(mono(10.0_f32)).color(BRAND));
                    }
                });

                ui.add_space(10.0_f32);
                ui.separator();
                ui.add_space(6.0_f32);

                ScrollArea::vertical().max_height(400.0_f32).show(ui, |ui| {
                    egui::Grid::new("update_table")
                        .striped(true)
                        .num_columns(7)
                        .spacing(vec2(14.0_f32, 8.0_f32))
                        .min_row_height(32.0_f32)
                        .show(ui, |ui| {
                            let headers = if ko {
                                ["#", "프로그램", "연동 저장소", "현재 버전", "최신 버전", "상태", "동작"]
                            } else {
                                ["#", "APP", "REPOSITORY", "CURRENT", "LATEST", "STATUS", "ACTION"]
                            };
                            for h in headers {
                                ui.label(RichText::new(h).font(mono(10.0_f32)).color(DIM));
                            }
                            ui.end_row();

                            for (idx, e) in self.entries.iter().enumerate() {
                                if !self.can_update(e) {
                                    continue;
                                }
                                number_badge(ui, e.meta.order, hex(&e.meta.accent));
                                ui.label(RichText::new(e.meta.name()).strong().color(INK));

                                // Repository Column (Official or Custom User Fork)
                                ui.horizontal(|ui| {
                                    if let Some(custom) = self.state.custom_repos.get(&e.meta.id) {
                                        let short_name = custom.trim_start_matches("https://github.com/").trim_start_matches("http://github.com/");
                                        Frame::new()
                                            .fill(Color32::from_rgb(0x10, 0x24, 0x36))
                                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x3E, 0x98, 0xFA)))
                                            .inner_margin(Margin::symmetric(4, 1))
                                            .show(ui, |ui| {
                                                ui.label(RichText::new(format!("🔗 {short_name}")).font(mono(8.5_f32)).color(Color32::from_rgb(0x6A, 0xC4, 0xFF)));
                                            });
                                    } else {
                                        ui.label(RichText::new(if ko { "공식 업스트림" } else { "Official" }).font(mono(8.5_f32)).color(DIM));
                                    }
                                    let edit_btn = egui::Button::new(RichText::new("⚙").font(mono(8.5_f32)).color(MUTED))
                                        .stroke(Stroke::NONE)
                                        .fill(Color32::TRANSPARENT);
                                    if ui.add(edit_btn).on_hover_text(if ko { "저장소 주소 변경 (내 깃허브 연동)" } else { "Change repository URL (Link My GitHub)" }).clicked() {
                                        actions.push(Action::EditRepo(e.meta.id.clone()));
                                    }
                                });

                                let cur_ver = e.version.as_deref().unwrap_or("—");
                                ui.label(RichText::new(format!("v{cur_ver}")).font(mono(10.5_f32)).color(MUTED));

                                let latest = self.updater.latest_version(&e.meta.id);
                                let is_updating = self.updater.is_updating(&e.meta.id);
                                let pending = self.updater.pending_update(&e.meta.id, e.version.as_deref());
                                let has_update = pending.is_some();
                                let is_upstream = pending.as_ref().is_some_and(|(s, _)| *s == crate::updater::UpdateSource::Upstream);
                                // My GitHub updates are yellow; original-repository versions are lavender.
                                let tint = if is_upstream { BRAND } else { WARN };

                                let latest_str = if let Some((_, v)) = &pending {
                                    v.as_str()
                                } else if let (Some(cur), Some(lat)) = (e.version.as_deref(), latest.as_deref()) {
                                    if crate::updater::is_newer(cur, lat) {
                                        cur
                                    } else {
                                        lat
                                    }
                                } else {
                                    latest.as_deref().unwrap_or(cur_ver)
                                };

                                if has_update {
                                    let src = match (ko, is_upstream) {
                                        (true, true) => "원본",
                                        (true, false) => "내 깃허브",
                                        (false, true) => "original",
                                        (false, false) => "my GitHub",
                                    };
                                    ui.label(RichText::new(format!("v{latest_str} ({src})")).font(mono(10.0_f32)).strong().color(tint));
                                } else {
                                    ui.label(RichText::new(format!("v{latest_str}")).font(mono(10.5_f32)).color(DIM));
                                }

                                if is_updating {
                                    let (p, desc) = self.updater.get_progress(&e.meta.id).unwrap_or((0.15, if ko { "업데이트 중...".to_string() } else { "Updating...".to_string() }));
                                    let pct_val = (p * 100.0) as u32;
                                    ui.label(RichText::new(format!("⏳ {pct_val}% · {desc}")).font(mono(10.0_f32)).color(WARN));
                                } else if has_update {
                                    let status = match (ko, is_upstream) {
                                        (true, true) => "원본 저장소 새 버전",
                                        (true, false) => "⚡ 내 깃허브 새 버전",
                                        (false, true) => "Newer in original repo",
                                        (false, false) => "⚡ My GitHub update",
                                    };
                                    ui.label(RichText::new(status).font(mono(10.0_f32)).strong().color(tint));
                                } else if latest.is_some() {
                                    ui.label(RichText::new(if ko { "✔ 최신 상태" } else { "✔ Up to date" }).font(mono(10.0_f32)).color(OK));
                                } else {
                                    ui.label(RichText::new(if ko { "확인 대기" } else { "Ready" }).font(mono(10.0_f32)).color(DIM));
                                }

                                if is_updating {
                                    let p = self.updater.get_progress(&e.meta.id).map(|(v, _)| v).unwrap_or(0.15);
                                    let pb = egui::ProgressBar::new(p)
                                        .show_percentage()
                                        .fill(Color32::from_rgb(0xF5, 0xC0, 0x40));
                                    ui.add_sized(vec2(80.0_f32, 20.0_f32), pb);
                                } else if has_update {
                                    let lbl = match (ko, is_upstream) {
                                        (true, true) => "원본으로 업데이트",
                                        (true, false) => "⚡ 지금 업데이트",
                                        (false, true) => "Update from original",
                                        (false, false) => "⚡ Update",
                                    };
                                    let btn = egui::Button::new(RichText::new(lbl).font(mono(10.0_f32)).strong().color(Color32::from_rgb(0x18, 0x12, 0x05)))
                                        .fill(tint)
                                        .stroke(Stroke::new(1.0_f32, tint));
                                    if ui.add(btn).clicked() {
                                        actions.push(Action::Update(idx));
                                    }
                                } else {
                                    let _ = ui.add_enabled(
                                        false,
                                        egui::Button::new(RichText::new(if ko { "✔ 완료" } else { "✔ Done" }).font(mono(10.0_f32)).color(DIM)),
                                    );
                                }
                                ui.end_row();
                            }
                        });
                });
            });
        self.show_updates = open;
    }
}
