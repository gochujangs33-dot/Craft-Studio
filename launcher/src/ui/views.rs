//! Installed app filters, library and table view.

use super::*;

impl Launcher {
    pub(super) fn visible(&self) -> Vec<usize> {
        let q = self.search.trim().to_lowercase();
        let lang = &self.state.language;
        let mut v: Vec<usize> = (0..self.entries.len())
            .filter(|&i| {
                let e = &self.entries[i];
                if !self.installed(e) {
                    return false;
                }
                let pass = match self.filter {
                    Filter::All => true,
                    Filter::Classic => e.meta.group == "classic",
                    Filter::New => e.meta.group == "new",
                    Filter::Running => e.status == Status::Running,
                };
                pass && (q.is_empty()
                    || e.meta.name().to_lowercase().contains(&q)
                    || e.meta.tagline(lang).to_lowercase().contains(&q)
                    || e.meta.like(lang).to_lowercase().contains(&q)
                    || e.meta.extensions.iter().any(|x| *x == q.trim_start_matches('.')))
            })
            .collect();
        match self.state.sort {
            1 => v.sort_by_key(|&i| self.entries[i].meta.name()),
            2 => v.sort_by_key(|&i| {
                std::cmp::Reverse(self.state.last_opened.get(&self.entries[i].meta.id).copied().unwrap_or(0))
            }),
            _ => v.sort_by_key(|&i| self.entries[i].meta.order),
        }
        v
    }

    /// "New launcher on my GitHub" banner with a one-click self-update. Returns whether it was shown.
    pub(super) fn launcher_update_banner(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) -> bool {
        let Some(rel) = self.launcher_release.clone() else { return false };
        let ko = self.is_ko();
        Frame::new()
            .fill(OK.gamma_multiply(0.10_f32))
            .stroke(Stroke::new(1.0_f32, OK.gamma_multiply(0.45_f32)))
            .corner_radius(R_LG)
            .inner_margin(Margin::symmetric(16, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    if self.self_updating {
                        ui.spinner();
                    } else {
                        ui.label(RichText::new("⬆").size(18.0_f32).color(OK));
                    }
                    ui.vertical(|ui| {
                        let cur = crate::self_update::CURRENT_VERSION;
                        let title = if ko {
                            format!("ArtCraft Studio 런처 새 버전 v{} (현재 v{cur})", rel.version)
                        } else {
                            format!("ArtCraft Studio launcher v{} available (current v{cur})", rel.version)
                        };
                        let sub = if self.self_updating {
                            if ko { "다운로드하고 교체하는 중입니다. 끝나면 자동으로 다시 시작합니다." } else { "Downloading and swapping; restarts automatically when done." }
                        } else if ko {
                            "런처만 교체하고 다시 시작합니다. 설치된 앱과 작업 파일(SavedFiles)은 그대로입니다."
                        } else {
                            "Only the launcher is replaced, then restarted. Installed apps and SavedFiles stay as they are."
                        };
                        ui.label(RichText::new(title).size(13.0_f32).strong().color(OK));
                        ui.label(RichText::new(sub).size(11.5_f32).color(MUTED));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let lbl = if ko { "런처 업데이트" } else { "Update launcher" };
                        ui.add_enabled_ui(!self.self_updating, |ui| {
                            if primary_button(ui, lbl, OK, vec2(0.0_f32, 32.0_f32)).clicked() {
                                actions.push(Action::UpdateLauncher);
                            }
                        });
                    });
                });
            });
        true
    }

    pub(super) fn launcher_view(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let ko = self.is_ko();
        let total = self.installed_count();
        let running = self
            .entries
            .iter()
            .filter(|e| self.installed(e) && e.status == Status::Running)
            .count();
        let classic = self
            .entries
            .iter()
            .filter(|e| self.installed(e) && e.meta.group == "classic")
            .count();

        if total == 0 {
            ui.add_space(60.0);
            ui.vertical_centered(|ui| {
                ui.heading(if ko { "설치된 앱이 없습니다" } else { "No installed apps" });
                ui.add_space(12.0);
                if primary_button(ui, if ko { "미설치 앱 보기" } else { "Browse apps" }, BRAND, vec2(150.0,36.0)).clicked() {
                    self.tab = Tab::Available;
                    self.filter = Filter::All;
                    self.search.clear();
                }
            });
            return;
        }

        // Page header: title + subtitle on the left, search / view / rescan on the right
        ui.horizontal_wrapped(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0_f32;
                ui.label(RichText::new(if ko { "설치된 앱" } else { "Installed" }).size(24.0_f32).strong().color(INK));
                let sub = if ko {
                    format!("{total}개 설치됨")
                } else {
                    format!("{total} apps installed")
                };
                ui.label(RichText::new(sub).size(12.5_f32).color(MUTED));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_button(ui, "⟳", if ko { "앱 및 폴더 다시 스캔" } else { "Rescan apps and folders" }, false).clicked() {
                    actions.push(Action::Rescan);
                }
                let view_labels = if ko { ["▦ 그리드", "☰ 목록"] } else { ["▦ Grid", "☰ List"] };
                if let Some(i) = segmented(ui, &view_labels, self.state.table_view as usize) {
                    self.state.table_view = i == 1;
                }
                let hint = if ko { "🔍  앱 이름 또는 .확장자 검색" } else { "🔍  Search apps or .ext" };
                ui.add(
                    TextEdit::singleline(&mut self.search)
                        .hint_text(RichText::new(hint).color(DIM))
                        .desired_width(240.0_f32)
                        .margin(Margin::symmetric(12, 7)),
                );
            });
        });
        ui.add_space(16.0_f32);

        if self.launcher_update_banner(ui, actions) {
            ui.add_space(10.0_f32);
        }

        // Update banner: one-click update right from the main screen
        let upd_count = self.available_update_count();
        let is_updating = self.updater.has_active_updates() && !self.installs.running();
        if upd_count > 0 || is_updating {
            Frame::new()
                .fill(WARN.gamma_multiply(0.10_f32))
                .stroke(Stroke::new(1.0_f32, WARN.gamma_multiply(0.45_f32)))
                .corner_radius(R_LG)
                .inner_margin(Margin::symmetric(16, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        if is_updating {
                            let (pct, desc) = self.updater.overall_progress().unwrap_or((0.15, if ko { "업데이트 진행 중...".to_string() } else { "Updating...".to_string() }));
                            ui.spinner();
                            ui.vertical(|ui| {
                                let head = if ko { format!("업데이트 진행 중 · {}%", (pct * 100.0) as u32) } else { format!("Updating · {}%", (pct * 100.0) as u32) };
                                ui.label(RichText::new(head).size(13.0_f32).strong().color(WARN));
                                ui.label(RichText::new(desc).size(11.5_f32).color(MUTED));
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if secondary_button(ui, if ko { "진행 상황 보기" } else { "View progress" }, vec2(0.0_f32, 32.0_f32)).clicked() {
                                    self.show_progress_modal = true;
                                }
                                ui.add(egui::ProgressBar::new(pct).desired_width(180.0_f32).corner_radius(R_SM).fill(WARN));
                            });
                        } else {
                            ui.label(RichText::new("✨").size(18.0_f32));
                            ui.vertical(|ui| {
                                let title = if ko { format!("새 업데이트 {upd_count}개") } else { format!("{upd_count} update(s) available") };
                                let sub = if ko { "작업 파일(SavedFiles)은 그대로 유지됩니다." } else { "Your SavedFiles are never touched." };
                                ui.label(RichText::new(title).size(13.0_f32).strong().color(WARN));
                                ui.label(RichText::new(sub).size(11.5_f32).color(MUTED));
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let lbl = if ko { "모두 업데이트" } else { "Update all" };
                                if primary_button(ui, lbl, WARN, vec2(0.0_f32, 32.0_f32)).clicked() {
                                    actions.push(Action::UpdateAll);
                                }
                                if secondary_button(ui, if ko { "자세히" } else { "Details" }, vec2(0.0_f32, 32.0_f32)).clicked() {
                                    self.show_updates = true;
                                }
                            });
                        }
                    });
                });
            ui.add_space(16.0_f32);
        }

        // Filter pills + sort
        ui.horizontal(|ui| {
            let filter_labels = if ko {
                [
                    (Filter::All, format!("전체  {total}")),
                    (Filter::Classic, format!("클래식  {classic}")),
                    (Filter::New, format!("신규  {}", total - classic)),
                    (Filter::Running, format!("실행 중  {running}")),
                ]
            } else {
                [
                    (Filter::All, format!("All  {total}")),
                    (Filter::Classic, format!("Classic  {classic}")),
                    (Filter::New, format!("New  {}", total - classic)),
                    (Filter::Running, format!("Running  {running}")),
                ]
            };
            for (f, label) in filter_labels {
                if chip(ui, &label, self.filter == f, true).clicked() {
                    self.filter = f;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let labels = if ko { ["기본 순서", "이름순", "최근 실행순"] } else { ["Suite order", "Name", "Recently opened"] };
                ComboBox::from_id_salt("sort")
                    .selected_text(labels[self.state.sort.min(2) as usize])
                    .width(130.0_f32)
                    .show_ui(ui, |ui| {
                        for (i, l) in labels.iter().enumerate() {
                            ui.selectable_value(&mut self.state.sort, i as u8, *l);
                        }
                    });
                ui.label(RichText::new(if ko { "정렬" } else { "Sort" }).size(12.0_f32).color(DIM));
            });
        });
        ui.add_space(18.0_f32);

        let visible = self.visible();
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if visible.is_empty() {
                ui.add_space(60.0_f32);
                ui.vertical_centered(|ui| {
                    let no_app_msg = if ko { "일치하는 앱이 없습니다" } else { "No apps match" };
                    let no_app_sub = if ko { "다른 검색어나 필터를 선택해보세요." } else { "Try a different filter or search term." };
                    ui.label(RichText::new("🔍").size(32.0_f32).color(DIM));
                    ui.add_space(6.0_f32);
                    ui.label(RichText::new(no_app_msg).size(16.0_f32).strong().color(INK));
                    ui.label(RichText::new(no_app_sub).size(12.5_f32).color(MUTED));
                });
                return;
            }
            if self.state.table_view {
                self.table(ui, &visible, actions);
            } else if self.state.sort == 0 && self.filter == Filter::All {
                let sections = if ko {
                    [("classic", "클래식 크리에이티브"), ("new", "신규 프로덕티비티")]
                } else {
                    [("classic", "Classic creative apps"), ("new", "New productivity apps")]
                };
                for (group, title) in sections.iter() {
                    let idx: Vec<usize> =
                        visible.iter().copied().filter(|&i| self.entries[i].meta.group == *group).collect();
                    if idx.is_empty() {
                        continue;
                    }
                    section_header(ui, title, idx.len(), ko);
                    self.grid(ui, &idx, actions);
                    ui.add_space(22.0_f32);
                }
            } else {
                let all_title = if ko { "프로그램" } else { "Apps" };
                section_header(ui, all_title, visible.len(), ko);
                self.grid(ui, &visible, actions);
            }
        });
    }

    pub(super) fn table(&self, ui: &mut egui::Ui, idx: &[usize], actions: &mut Vec<Action>) {
        let ko = self.is_ko();
        let lang = &self.state.language;
        Frame::new().fill(CARD).stroke(Stroke::new(1.0_f32, LINE)).corner_radius(R_LG).inner_margin(Margin::same(18)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::Grid::new("apps_table")
                .num_columns(6)
                .striped(true)
                .spacing(vec2(22.0_f32, 10.0_f32))
                .min_row_height(32.0_f32)
                .show(ui, |ui| {
                    let headers = if ko {
                        ["#", "프로그램", "설명", "대체 대상", "실행 상태", ""]
                    } else {
                        ["#", "App", "Description", "Alternative to", "Status", ""]
                    };
                    for h in headers {
                        ui.label(RichText::new(h).size(11.5_f32).strong().color(DIM));
                    }
                    ui.end_row();
                    for &i in idx {
                        let e = &self.entries[i];
                        let accent = hex(&e.meta.accent);
                        number_badge(ui, e.meta.order, accent);
                        let row_resp = ui.horizontal(|ui| {
                            if let Some(tex) = self.icons.get(&e.meta.id) {
                                ui.add(egui::Image::new((tex.id(), vec2(28.0_f32, 28.0_f32))).corner_radius(R_SM));
                                ui.add_space(8.0_f32);
                            }
                            ui.spacing_mut().item_spacing.x = 0.0_f32;
                            let (p1, p2) = e.meta.display_parts();
                            ui.label(RichText::new(&p1).strong().size(14.0_f32).color(INK));
                            ui.label(RichText::new(&p2).strong().size(14.0_f32).color(accent));
                            if e.is_custom_mod {
                                ui.add_space(4.0_f32);
                                tag(ui, "MOD", Color32::from_rgb(0xC0, 0x84, 0xFC));
                            }
                        }).response;
                        row_resp.on_hover_ui(|ui| tooltip_frame(ui, |ui| show_app_tooltip(ui, e, lang, ko)));
                        ui.label(RichText::new(e.meta.tagline(lang)).size(12.5_f32).color(MUTED));
                        ui.label(RichText::new(e.meta.like(lang)).size(12.5_f32).color(accent.gamma_multiply(0.9_f32)));
                        
                        // Status indicator
                        let running_pids = self.runner.pids(&e.meta.id);
                        if !running_pids.is_empty() {
                            running_badge(ui, running_pids.len(), accent, ko);
                        } else {
                            ui.label(RichText::new(if ko { "대기" } else { "Ready" }).size(12.0_f32).color(DIM));
                        }

                        let label = if ko { "▶  실행" } else { "▶  Launch" };
                        if primary_button(ui, label, accent, vec2(96.0_f32, 30.0_f32)).clicked() {
                            actions.push(Action::Open(i));
                        }
                        ui.end_row();
                    }
                });
        });
    }
}
