//! Responsive grid and installed app cards.

use super::*;

impl Launcher {
    pub(super) fn card_size_label(&self, e: &AppEntry) -> String {
        let ko = self.is_ko();
        if e.exe.is_some() && e.size_bytes > 0 {
            let label = if ko { "설치 용량" } else { "Installed" };
            return format!("{label}  {}", apps::fmt_size(e.size_bytes));
        }
        if e.meta.web_app {
            return if ko { "웹 앱 · 설치 불필요" } else { "Web app · No install" }.into();
        }
        if e.exe.is_none() && !self.state.custom_repos.contains_key(&e.meta.id) {
            let sizes = &e.meta.install_bytes;
            if let Some(&bytes) = sizes.get(std::env::consts::OS).filter(|&&n| n > 0) {
                let label = if ko { "설치 예상" } else { "Est. installed" };
                return format!("{label}  {}", apps::fmt_size(bytes));
            }
            if let Some(&bytes) = sizes.get("windows").filter(|&&n| n > 0) {
                let label = if ko { "Windows 기준" } else { "Windows reference" };
                return format!("{label}  {}", apps::fmt_size(bytes));
            }
        }
        if ko { "용량 미확인" } else { "Size unknown" }.into()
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
                    if !e.meta.web_app && !e.is_custom_mod {
                        if ui.button(if ko { "설치 위치 변경…" } else { "Change install location…" }).clicked() {
                            actions.push(Action::Relocate(i));
                            ui.close_menu();
                        }
                    }
                    if !e.meta.managed_by_launcher() {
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
                    }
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
        ui.painter().text(
            pos2(inner.left(), btn_rect.top() - 10.0),
            Align2::LEFT_BOTTOM,
            self.card_size_label(e),
            egui::FontId::proportional(12.0),
            MUTED,
        );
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
                (_, true) if e.meta.id == crate::cardcraft::ID && !e.is_custom_mod => "브라우저에서 열기",
                (_, false) if e.meta.id == crate::cardcraft::ID && !e.is_custom_mod => "Open in browser",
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
}
