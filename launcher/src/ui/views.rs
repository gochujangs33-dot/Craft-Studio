//! Main views: top bar, status bar, launcher card grid / table and the suite overview.

#[allow(unused_imports)]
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

    // ------------------------------------------------------------ sidebar / status bar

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

    // ------------------------------------------------------------ launcher page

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

    pub(super) fn grid(&self, ui: &mut egui::Ui, idx: &[usize], actions: &mut Vec<Action>) {
        let gap = 14.0_f32;
        let avail = (ui.available_width() - 2.0_f32).max(280.0_f32);
        let target_w = 236.0_f32;
        let cols = (((avail + gap) / (target_w + gap)).floor() as usize).clamp(2, 6);
        let total_gap = gap * (cols - 1) as f32;
        let w = ((avail - total_gap) / cols as f32).floor();
        let h = 220.0_f32;

        for row in idx.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(gap, 0.0_f32);
                for &i in row {
                    self.card(ui, i, vec2(w, h), actions);
                }
            });
            ui.add_space(gap);
        }
    }

    /// App card: icon + name header, tags and alternative-to line, description, full-width launch button.
    pub(super) fn card(&self, ui: &mut egui::Ui, i: usize, size: egui::Vec2, actions: &mut Vec<Action>) {
        let ko = self.is_ko();
        let lang = &self.state.language;
        let e = &self.entries[i];
        let accent = hex(&e.meta.accent);
        let (rect, card_resp) = ui.allocate_exact_size(size, Sense::hover());
        card_resp.on_hover_ui(|ui| tooltip_frame(ui, |ui| show_app_tooltip(ui, e, lang, ko)));

        let hovered = ui.rect_contains_pointer(rect);
        let t = ui.ctx().animate_bool_with_time(Id::new(("card_anim", i)), hovered, 0.15_f32);
        let rect = rect.translate(vec2(0.0_f32, -2.0_f32 * t));

        // Surface: soft drop shadow, accent-tinted border on hover
        let p = ui.painter();
        let shadow = egui::epaint::Shadow {
            offset: [0, (4.0_f32 + 6.0_f32 * t) as i8],
            blur: (12.0_f32 + 14.0_f32 * t) as u8,
            spread: 0,
            color: Color32::from_black_alpha((70.0_f32 + 50.0_f32 * t) as u8),
        };
        p.add(shadow.as_shape(rect, R_LG));
        p.rect_filled(rect, R_LG, lerp(CARD, CARD_HOVER, t));
        p.rect_stroke(rect, R_LG, Stroke::new(1.0_f32, lerp(LINE, accent.gamma_multiply(0.55_f32), t)), StrokeKind::Inside);
        // Accent strip along the top edge
        let strip = Rect::from_min_size(rect.left_top() + vec2(R_LG as f32, 0.0_f32), vec2(rect.width() - 2.0_f32 * R_LG as f32, 2.0_f32));
        p.rect_filled(strip, 1.0_f32, accent.gamma_multiply(0.25_f32 + 0.6_f32 * t));

        let inner = rect.shrink(16.0_f32);
        let mut cui = ui.new_child(UiBuilder::new().max_rect(inner).layout(Layout::top_down(Align::Min)));
        cui.spacing_mut().item_spacing = vec2(0.0_f32, 4.0_f32);

        // Header row: icon, name / version, overflow menu
        cui.horizontal(|ui| {
            let icon_size = 48.0_f32;
            if let Some(tex) = self.icons.get(&e.meta.id) {
                ui.add(egui::Image::new((tex.id(), vec2(icon_size, icon_size))).corner_radius(R_MD));
            } else {
                let (icon_rect, _) = ui.allocate_exact_size(vec2(icon_size, icon_size), Sense::hover());
                let p = ui.painter();
                p.rect_filled(icon_rect, R_MD, accent.gamma_multiply(0.2_f32));
                let prefix_2: String = e.meta.prefix.chars().take(2).collect();
                p.text(icon_rect.center(), Align2::CENTER_CENTER, prefix_2, egui::FontId::proportional(20.0_f32), accent);
            }
            ui.add_space(4.0_f32);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0_f32;
                ui.add_space(3.0_f32);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0_f32;
                    let (p1, p2) = e.meta.display_parts();
                    ui.label(RichText::new(&p1).size(16.0_f32).strong().color(INK));
                    ui.label(RichText::new(&p2).size(16.0_f32).strong().color(accent));
                });
                let ver = e
                    .version
                    .as_deref()
                    .map(|v| format!("v{v}"))
                    .unwrap_or_else(|| if e.meta.web_app { "Web".into() } else { "—".into() });
                ui.label(RichText::new(ver).font(mono(10.5_f32)).color(DIM));
            });
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                ui.menu_button(RichText::new("···").size(15.0_f32).color(MUTED), |ui| {
                    ui.set_min_width(240.0_f32);
                    let save_folder_txt = if ko { format!("📁  {} 저장 폴더 열기", e.meta.name()) } else { format!("📁  Open {} save folder", e.meta.name()) };
                    if ui.button(save_folder_txt).clicked() {
                        actions.push(Action::Folder(e.save_dir.clone()));
                        ui.close_menu();
                    }
                    if e.exe.is_some() && ui.button(if ko { "📂  실행 파일 위치 열기" } else { "📂  Show app folder" }).clicked() {
                        actions.push(Action::Folder(e.dir.clone()));
                        ui.close_menu();
                    }
                    ui.separator();
                    let upd_txt = if ko { format!("⟲  {} 업데이트", e.meta.name()) } else { format!("⟲  Update {}", e.meta.name()) };
                    let mod_tip = if ko { "수정본 보호를 위해 업데이트가 비활성화됩니다." } else { "Updates are disabled to protect your custom build." };
                    if !e.meta.web_app && ui.add_enabled(self.can_update(e), egui::Button::new(upd_txt)).on_disabled_hover_text(mod_tip).clicked() {
                        actions.push(Action::Update(i));
                        ui.close_menu();
                    }
                    if !e.meta.web_app && ui.button(if ko { "🔗  내 깃허브 저장소(포크) 연동..." } else { "🔗  Link my GitHub repository..." }).clicked() {
                        actions.push(Action::EditRepo(e.meta.id.clone()));
                        ui.close_menu();
                    }
                    ui.separator();
                    let repo_target = self.state.custom_repos.get(&e.meta.id).cloned().unwrap_or_else(|| e.meta.repo.clone());
                    if ui.button(if ko { "↗  깃허브 저장소 열기" } else { "↗  GitHub repository" }).clicked() {
                        actions.push(Action::Url(repo_target));
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button(if ko { "라이선스 보기" } else { "View license" }).clicked() {
                        actions.push(Action::ViewLicense(e.meta.id.clone()));
                        ui.close_menu();
                    }
                    let del_txt = if ko {
                        format!("🗑  {} 삭제 및 업데이트 차단", e.meta.name())
                    } else {
                        format!("🗑  Uninstall & block {}", e.meta.name())
                    };
                    if ui.button(RichText::new(del_txt).color(ERR)).clicked() {
                        actions.push(Action::RequestUninstall(i));
                        ui.close_menu();
                    }
                });
            });
        });

        cui.add_space(10.0_f32);

        // Tags + alternative-to line
        cui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0_f32;
            let running_pids = self.runner.pids(&e.meta.id);
            if !running_pids.is_empty() {
                running_badge(ui, running_pids.len(), accent, ko);
            }
            if e.meta.group == "new" {
                tag(ui, "NEW", accent);
            }
            if e.is_custom_mod {
                tag(ui, if ko { "수정본" } else { "MOD" }, Color32::from_rgb(0xC0, 0x84, 0xFC));
            }
            if self.state.custom_repos.contains_key(&e.meta.id) {
                tag(ui, if ko { "내 저장소" } else { "MY REPO" }, Color32::from_rgb(0x6A, 0xC4, 0xFF));
            }
            ui.add(egui::Label::new(RichText::new(e.meta.like(lang)).size(11.5_f32).color(accent.gamma_multiply(0.95_f32))).truncate());
        });
        cui.add_space(2.0_f32);
        cui.add(egui::Label::new(RichText::new(e.meta.tagline(lang)).size(12.0_f32).color(MUTED)).truncate());

        // Footer button pinned to the bottom
        let btn_h = 36.0_f32;
        let btn_rect = Rect::from_min_max(pos2(inner.left(), inner.bottom() - btn_h), inner.max);
        let mut bui = ui.new_child(UiBuilder::new().max_rect(btn_rect).layout(Layout::left_to_right(Align::Center)));

        if self.updater.is_updating(&e.meta.id) {
            let pct = self.updater.get_progress(&e.meta.id).map(|(p, _)| p).unwrap_or(0.05);
            let txt = if ko { format!("준비 중 {}%", (pct * 100.0) as u32) } else { format!("Preparing {}%", (pct * 100.0) as u32) };
            bui.add(
                egui::ProgressBar::new(pct)
                    .desired_width(btn_rect.width())
                    .desired_height(btn_h)
                    .corner_radius(R_MD)
                    .fill(accent.gamma_multiply(0.8_f32))
                    .text(RichText::new(txt).size(12.0_f32).color(INK)),
            );
        } else {
            let label = match (e.meta.web_app, ko) {
                (false, true) => "▶  실행",
                (false, false) => "▶  Launch",
                (true, true) => "웹 앱 열기",
                (true, false) => "Open web app",
            };
            let fill = lerp(accent.gamma_multiply(0.22_f32), accent, t);
            let fg = if t > 0.5_f32 { Color32::WHITE } else { lerp(accent, Color32::WHITE, 0.55_f32) };
            let open_btn = bui.add(
                egui::Button::new(RichText::new(label).size(13.0_f32).strong().color(fg))
                    .fill(fill)
                    .stroke(Stroke::NONE)
                    .corner_radius(R_MD)
                    .min_size(vec2(btn_rect.width(), btn_h)),
            );
            if open_btn.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                actions.push(Action::Open(i));
            }
        }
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
