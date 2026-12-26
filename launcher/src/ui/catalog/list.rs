//! Search, multi-select and download rows for missing apps.

use super::*;

impl Launcher {
    pub(in crate::ui) fn catalog_view(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let ko = self.is_ko();
        let (missing, eligible, all) = self.catalog_choices();
        self.installs.selected.retain(|id| eligible.contains(id));
        let selected: Vec<_> = missing
            .iter()
            .map(|&i| &self.entries[i].meta.id)
            .filter(|id| self.installs.selected.contains(*id))
            .cloned()
            .collect();
        let count = selected.len();
        ui.horizontal_wrapped(|ui| {
            ui.heading(
                RichText::new(if ko { "미설치 앱" } else { "Not installed" })
                    .size(24.0)
                    .color(INK),
            );
            ui.add_space(8.0);
            ui.add(
                TextEdit::singleline(&mut self.search)
                    .desired_width(190.0)
                    .margin(Margin::symmetric(10, 7))
                    .hint_text(if ko {
                        "앱 이름, 기능, 확장자 검색"
                    } else {
                        "Search apps or extensions"
                    }),
            );
            if icon_button(ui, "⟳", if ko { "다시 스캔" } else { "Rescan" }, false).clicked() {
                actions.push(Action::Rescan);
            }
        });
        ui.add_space(6.0);
        let q = self.search.trim().trim_start_matches('.').to_lowercase();
        let guide = if self.installs.running() {
            let done = self.installs.completed;
            let total = done + self.installs.active.len() + self.installs.pending.len();
            if ko {
                format!("설치 진행 중  ·  {done} / {total}개 처리")
            } else {
                format!("Installing  ·  {done} / {total} processed")
            }
        } else if ko {
            "필요한 앱을 선택하세요. 설치가 끝나면 ‘설치된 앱’에서 실행할 수 있습니다.".into()
        } else {
            "Choose the apps you need. Open them from Installed once they’re ready.".into()
        };
        ui.label(RichText::new(guide).color(MUTED).size(13.0));
        ui.add_space(12.0);
        if self.launcher_update_banner(ui, actions) {
            ui.add_space(10.0);
        }
        if missing.is_empty() {
            ui.add_space(36.0);
            ui.vertical_centered(|ui| {
                ui.heading(if ko {
                    "모든 앱이 설치되었습니다"
                } else {
                    "All apps installed"
                });
                if primary_button(
                    ui,
                    if ko {
                        "설치된 앱 보기"
                    } else {
                        "View installed apps"
                    },
                    BRAND,
                    vec2(145.0, 34.0),
                )
                .clicked()
                {
                    self.tab = Tab::Launcher;
                    self.filter = Filter::All;
                    self.search.clear();
                }
            });
            return;
        }
        ui.horizontal_wrapped(|ui| {
            let label = if ko {
                format!("선택 받기 ({count})")
            } else {
                format!("Install selected ({count})")
            };
            ui.add_enabled_ui(count > 0, |ui| {
                if primary_button(ui, &label, BRAND, vec2(120.0, 34.0)).clicked() {
                    actions.push(Action::Install(selected));
                }
            });
            let label = if ko {
                format!("모두 받기 ({})", all.len())
            } else {
                format!("Install all ({})", all.len())
            };
            ui.add_enabled_ui(!all.is_empty(), |ui| {
                if secondary_button(ui, &label, vec2(110.0, 34.0))
                    .on_hover_text(if ko {
                        "검색어와 관계없이 미설치 앱 전체를 받습니다. 차단한 앱은 제외됩니다."
                    } else {
                        "Includes all search results and other missing apps, except blocked apps."
                    })
                    .clicked()
                {
                    actions.push(Action::Install(all));
                }
            });
            if count > 0 && link(ui, if ko { "선택 해제" } else { "Clear selection" }).clicked() {
                self.installs.selected.clear();
            }
        });
        ui.add_space(12.0);
        if missing.iter().any(|&i| self.is_disabled(&self.entries[i].meta.id)) {
            let note = if ko {
                "삭제한 앱은 모두 받기에서 제외됩니다. 다시 설치할 앱은 직접 선택하세요."
            } else {
                "Removed apps are excluded from Install all. Select them to reinstall."
            };
            ui.label(RichText::new(note).size(11.5).color(MUTED));
            ui.add_space(6.0);
        }
        ScrollArea::vertical()
            .id_salt("available_apps")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let matches: Vec<_> = missing
                    .into_iter()
                    .filter(|&i| {
                        let m = &self.entries[i].meta;
                        q.is_empty()
                            || m.name().to_lowercase().contains(&q)
                            || m.id.contains(&q)
                            || m.tagline(&self.state.language).to_lowercase().contains(&q)
                            || m.extensions.iter().any(|x| *x == q)
                    })
                    .collect();
                if matches.is_empty() {
                    ui.label(if ko {
                        "검색 결과가 없습니다."
                    } else {
                        "No matching apps."
                    });
                    return;
                }
                let cols = if ui.available_width() >= 1350.0 { 2 } else { 1 };
                for row in matches.chunks(cols) {
                    ui.columns(cols, |columns| {
                        for (&i, col) in row.iter().zip(columns) {
                            self.install_row(col, i, &eligible, actions);
                        }
                    });
                    ui.add_space(4.0);
                }
            });
    }

    fn install_row(&mut self, ui: &mut egui::Ui, i: usize, eligible: &HashSet<String>, actions: &mut Vec<Action>) {
        let ko = self.is_ko();
        let wide = ui.available_width() > 650.0;
        let e = &self.entries[i];
        let m = &e.meta;
        let name = m.name();
        let size = if self.state.install_roots.contains_key(&m.id) && !e.dir.parent().is_some_and(Path::is_dir) {
            if ko { "드라이브 연결 확인" } else { "Drive offline" }.to_string()
        } else {
            self.card_size_label(e)
        };
        let id = &m.id;
        let mut checked = self.installs.selected.contains(id);
        let failed = self.installs.failed.get(id);
        let blocked = self.is_disabled(id);
        let enabled = eligible.contains(id);
        let tint = hex(&m.accent);
        ui.push_id(id, |ui| {
            Frame::new()
                .fill(if checked { BRAND_SOFT } else { CARD })
                .corner_radius(R_MD)
                .inner_margin(Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.set_height(56.0);
                        let toggle = ui
                            .scope(|ui| {
                                ui.spacing_mut().icon_width = 19.0;
                                let off = &mut ui.visuals_mut().widgets.inactive;
                                off.bg_stroke = Stroke::new(1.2_f32, MUTED);
                                off.corner_radius = egui::CornerRadius::same(4);
                                if checked {
                                    off.bg_fill = BRAND;
                                }
                                ui.add_enabled(enabled, egui::Checkbox::without_text(&mut checked))
                                    .on_hover_text(if ko {
                                        format!("{name} 선택")
                                    } else {
                                        format!("Select {name}")
                                    })
                            })
                            .inner;
                        if toggle.changed() {
                            if checked {
                                self.installs.selected.insert(id.clone());
                            } else {
                                self.installs.selected.remove(id);
                            }
                        }
                        if let Some(icon) = self.icons.get(id) {
                            ui.add(egui::Image::new((icon.id(), vec2(34.0, 34.0))).corner_radius(R_SM));
                        } else {
                            number_badge(ui, m.order, tint);
                        }
                        ui.add_space(3.0);
                        let width = (ui.available_width() - if wide { 265.0 } else { 115.0 }).max(80.0);
                        ui.allocate_ui_with_layout(vec2(width, 56.0), Layout::top_down(Align::Min), |ui| {
                            ui.set_width(width);
                            ui.spacing_mut().item_spacing.y = 3.0;
                            ui.add(egui::Label::new(RichText::new(name).strong().size(14.0).color(INK)).truncate());
                            let detail = m.tagline(&self.state.language);
                            ui.add(egui::Label::new(RichText::new(detail).size(12.0).color(MUTED)).truncate())
                                .on_hover_text(m.description(&self.state.language));
                            ui.add(egui::Label::new(RichText::new(&size).size(12.0).color(INK)).truncate())
                                .on_hover_text(size);
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if let Some((p, desc)) = self.updater.get_progress(id) {
                                ui.add(egui::ProgressBar::new(p).desired_width(98.0).show_percentage())
                                    .on_hover_text(desc);
                            } else if !enabled {
                                ui.label(if ko { "대기 중" } else { "Queued" });
                            } else {
                                let label = match (ko, failed.is_some(), m.web_app, blocked) {
                                    (true, true, ..) => "다시 시도",
                                    (false, true, ..) => "Retry",
                                    (true, _, true, _) => "웹 앱 추가",
                                    (false, _, true, _) => "Add web app",
                                    (true, _, _, true) => "다시 설치",
                                    (false, _, _, true) => "Reinstall",
                                    (true, ..) => "받기",
                                    (false, ..) => "Install",
                                };
                                if secondary_button(ui, label, vec2(98.0, 31.0)).clicked() {
                                    actions.push(Action::Install(vec![id.clone()]));
                                }
                            }
                            if wide && link(ui, m.license_label()).clicked() {
                                actions.push(Action::ViewLicense(e.meta.id.clone()));
                            }
                        });
                    });
                    if let Some(msg) = failed {
                        ui.add(egui::Label::new(RichText::new(msg).size(11.5).color(ERR)).truncate())
                            .on_hover_text(msg);
                    }
                });
        });
    }
}
