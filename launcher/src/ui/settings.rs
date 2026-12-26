//! Preferences, custom save locations and file associations.

use super::*;

impl Launcher {
    pub(super) fn settings_window(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let ko = self.is_ko();
        let mut open = self.show_settings;
        let set_title = if ko { "환경설정" } else { "SETTINGS" };
        egui::Window::new(RichText::new(set_title).font(mono(11.0_f32)))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::RIGHT_TOP, vec2(-12.0_f32, 54.0_f32))
            .frame(Frame::window(&ctx.style()).inner_margin(Margin::same(16)))
            .show(ctx, |ui| {
                ui.set_width(400.0_f32);

                // --- 1. Language & Behavior ---
                ui.horizontal(|ui| {
                    ui.label(RichText::new(if ko { "언어" } else { "Language" }).font(mono(10.5_f32)).color(MUTED));
                    ui.add_space(8.0_f32);
                    if ui.selectable_value(&mut self.state.language, "ko".to_string(), "한국어").clicked() {
                        self.toast("언어를 한국어로 변경했습니다.", OK);
                    }
                    if ui.selectable_value(&mut self.state.language, "en".to_string(), "English").clicked() {
                        self.toast("Language switched to English.", OK);
                    }
                });
                ui.add_space(6.0_f32);
                let min_txt = if ko { "프로그램 실행 시 런처 최소화" } else { "Minimize launcher after opening an app" };
                ui.checkbox(&mut self.state.minimize_on_open, min_txt);
                ui.add_space(8.0_f32);
                ui.separator();
                ui.add_space(8.0_f32);

                // --- 2. Saved Files Folder Section ---
                let saves_hdr = if ko { "📁 작업 파일 저장 위치 (SavedFiles)" } else { "📁 SAVED FILES FOLDER" };
                ui.label(RichText::new(saves_hdr).font(mono(10.5_f32)).color(OK));
                ui.add_space(3.0_f32);

                ui.horizontal(|ui| {
                    ui.add(
                        TextEdit::singleline(&mut self.saves_dir_input)
                            .desired_width(ui.available_width() - 75.0_f32)
                            .font(mono(10.0_f32)),
                    );
                    let apply_txt = if ko { "적용" } else { "Apply" };
                    if ui.button(apply_txt).clicked() {
                        let p = PathBuf::from(self.saves_dir_input.trim());
                        if !p.as_os_str().is_empty() {
                            self.set_saves_dir(p);
                        }
                    }
                });
                ui.add_space(3.0_f32);
                ui.horizontal(|ui| {
                    let browse_txt = if ko { "📂 찾아보기" } else { "Browse..." };
                    if ui.button(browse_txt).clicked() {
                        self.browse_saves_dir();
                    }
                    let open_s_txt = if ko { "📁 폴더 열기" } else { "Open Folder" };
                    if ui.button(open_s_txt).clicked() {
                        actions.push(Action::Folder(self.saves_dir.clone()));
                    }
                    let reset_txt = if ko { "↺ 초기화" } else { "Reset" };
                    if ui.button(reset_txt).on_hover_text(if ko { "기본 SavedFiles 위치로 복원" } else { "Reset to default folder" }).clicked() {
                        self.reset_saves_dir();
                    }
                });
                ui.add_space(8.0_f32);
                ui.separator();
                ui.add_space(8.0_f32);

                // --- 3. Custom Apps Folder Section ---
                let custom_hdr = if ko { "🛠️ 커스텀 앱 위치 (custom_apps)" } else { "🛠️ CUSTOM MOD APPS FOLDER" };
                ui.label(RichText::new(custom_hdr).font(mono(10.5_f32)).color(Color32::from_rgb(0x7C, 0xA8, 0xFF)));
                ui.label(RichText::new(self.custom_apps_dir.display().to_string()).font(mono(10.0_f32)).color(MUTED));
                ui.add_space(3.0_f32);
                ui.horizontal(|ui| {
                    let open_c_txt = if ko { "📁 커스텀 폴더 열기" } else { "Open Folder" };
                    if ui.button(open_c_txt).clicked() {
                        actions.push(Action::Folder(self.custom_apps_dir.clone()));
                    }
                    let rescan_txt = if ko { "🔄 다시 스캔" } else { "Rescan" };
                    if ui.button(rescan_txt).clicked() {
                        actions.push(Action::Rescan);
                    }
                });
                ui.add_space(2.0_f32);
                let tip = if ko {
                    "💡 한글 패치/개조 .exe 보관용 (공식 앱보다 우선 실행)"
                } else {
                    "💡 Priority 1 folder for modded/translated apps"
                };
                ui.label(RichText::new(tip).size(10.5_f32).color(DIM));

                ui.add_space(8.0_f32);
                ui.separator();
                ui.add_space(8.0_f32);

                // --- 5b. Windows File Associations ---
                let assoc_hdr = if ko { "🔗 파일 확장자 자동 연결" } else { "🔗 FILE ASSOCIATIONS" };
                ui.label(RichText::new(assoc_hdr).font(mono(10.5_f32)).color(Color32::from_rgb(0x6C, 0xD6, 0xA0)));
                ui.add_space(3.0_f32);
                ui.horizontal(|ui| {
                    let reg_btn = if ko { "🔗 파일 연결 등록" } else { "Register Extensions" };
                    if ui.button(reg_btn).clicked() {
                        let active = self.active_entries();
                        let (d, o) = crate::assoc::register_all(&active);
                        let msg = if ko {
                            format!("파일 연결 등록 완료 (기본 실행 {}개, 연결프로그램 {}개)", d, o)
                        } else {
                            format!("Registered {} default & {} open-with extensions", d, o)
                        };
                        self.toast(&msg, OK);
                    }
                    let unreg_btn = if ko { "연결 해제" } else { "Unregister" };
                    if ui.button(unreg_btn).clicked() {
                        let n = crate::assoc::unregister_all(&self.entries);
                        let msg = if ko {
                            format!("ArtCraft 파일 연결 해제 완료 ({}개 앱)", n)
                        } else {
                            format!("Unregistered ArtCraft associations ({} apps)", n)
                        };
                        self.toast(&msg, OK);
                    }
                });

                ui.add_space(8.0_f32);
                ui.separator();
                ui.add_space(8.0_f32);

                // --- 6. Update Data Source Section ---
                let upd_hdr = if ko { "🌐 업데이트 소스 (GitHub)" } else { "🌐 UPDATE SOURCE (GITHUB)" };
                ui.horizontal(|ui| {
                    ui.label(RichText::new(upd_hdr).font(mono(10.5_f32)).color(Color32::from_rgb(0xF5, 0xC0, 0x40)));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new("gochujangs33-dot/Craft-Studio").font(mono(9.5_f32)).color(DIM));
                    });
                });
                ui.add_space(4.0_f32);
                ui.horizontal(|ui| {
                    let repo_btn = if ko { "🌐 GitHub 저장소" } else { "GitHub Repo" };
                    if ui.button(repo_btn).clicked() {
                        actions.push(Action::Url("https://github.com/gochujangs33-dot/Craft-Studio".to_string()));
                    }
                    let check_btn = if ko { "🔄 업데이트 확인" } else { "Check Updates" };
                    if ui.button(check_btn).clicked() {
                        actions.push(Action::CheckUpdates);
                    }
                });
            });
        self.show_settings = open;
    }

    fn set_saves_dir(&mut self, new_path: PathBuf) {
        if self.entries.iter().any(|e| apps::overlaps(&new_path, &e.dir)) || apps::overlaps(&new_path, &self.ai_root()) {
            self.toast(if self.is_ko() { "설치 폴더와 겹치지 않는 위치를 선택하세요." } else { "Choose a folder separate from installations." }, ERR);
            return;
        }
        if let Err(e) = std::fs::create_dir_all(&new_path) {
            let msg = if self.is_ko() {
                format!("폴더를 생성하거나 접근할 수 없습니다: {e}")
            } else {
                format!("Failed to access or create directory: {e}")
            };
            self.toast(msg, ERR);
            return;
        }
        self.saves_dir = new_path.clone();
        self.saves_dir_input = new_path.to_string_lossy().to_string();
        self.state.custom_saves_dir = Some(self.saves_dir_input.clone());
        self.state.save();
        self.saved_state = self.state.clone();

        for e in &mut self.entries {
            let app_save = self.saves_dir.join(e.meta.name());
            let _ = std::fs::create_dir_all(&app_save);
            e.save_dir = app_save;
        }
        let msg = if self.is_ko() {
            format!("작업 파일 저장 위치를 변경했습니다: {}", self.saves_dir.display())
        } else {
            format!("Saved files folder updated: {}", self.saves_dir.display())
        };
        self.toast(msg, OK);
    }

    fn reset_saves_dir(&mut self) {
        let def = apps::find_saves_dir(&self.exe_dir);
        self.saves_dir = def.clone();
        self.saves_dir_input = def.to_string_lossy().to_string();
        self.state.custom_saves_dir = None;
        self.state.save();
        self.saved_state = self.state.clone();

        for e in &mut self.entries {
            let app_save = self.saves_dir.join(e.meta.name());
            let _ = std::fs::create_dir_all(&app_save);
            e.save_dir = app_save;
        }
        let msg = if self.is_ko() {
            "작업 파일 저장 위치를 기본값으로 초기화했습니다."
        } else {
            "Reset saved files folder to default."
        };
        self.toast(msg, OK);
    }

    fn browse_saves_dir(&mut self) {
        // Native folder picker via rfd. The previous PowerShell picker decoded its stdout as UTF-8
        // while PowerShell wrote the OEM code page, so Korean folder names came back garbled.
        let title = if self.is_ko() {
            "작업 파일 저장 위치(SavedFiles) 선택"
        } else {
            "Select SavedFiles folder"
        };
        let mut dialog = rfd::FileDialog::new().set_title(title);
        if self.saves_dir.is_dir() {
            dialog = dialog.set_directory(&self.saves_dir);
        }
        if let Some(path) = dialog.pick_folder() {
            self.set_saves_dir(path);
        }
    }
}
