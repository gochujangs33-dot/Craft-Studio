//! Modal windows: update progress, update center, repository editor and settings.

#[allow(unused_imports)]
use super::*;

impl Launcher {

    pub(super) fn progress_modal(&mut self, ctx: &egui::Context) {
        if !self.show_progress_modal {
            return;
        }

        let ko = self.is_ko();
        let is_updating = self.updater.has_active_updates();
        let (overall_pct, overall_desc) = self.updater.overall_progress().unwrap_or((1.0, if ko { "업데이트 완료".to_string() } else { "Complete".to_string() }));
        let pct_int = (overall_pct * 100.0) as u32;

        let title = if ko {
            "🔄 소프트웨어 업데이트 & 파일 교체"
        } else {
            "🔄 SOFTWARE UPDATE & REPLACEMENT"
        };

        let mut is_open = self.show_progress_modal;
        let mut close_requested = false;

        egui::Window::new(RichText::new(title).font(mono(11.5_f32)))
            .open(&mut is_open)
            .collapsible(false)
            .resizable(false)
            .order(Order::Foreground)
            .anchor(Align2::CENTER_CENTER, vec2(0.0_f32, 0.0_f32))
            .default_width(520.0_f32)
            .frame(Frame::window(&ctx.style()).inner_margin(Margin::same(20)))
            .show(ctx, |ui| {
                ui.set_width(500.0_f32);

                if is_updating {
                    // Header Status
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("⏳").size(24.0_f32));
                        ui.vertical(|ui| {
                            let title = if ko {
                                format!("최신 버전 다운로드 및 교체 진행 중 ({pct_int}%)")
                            } else {
                                format!("Downloading and replacing files ({pct_int}%)")
                            };
                            ui.label(RichText::new(title).size(15.0_f32).strong().color(Color32::from_rgb(0xF5, 0xC0, 0x40)));
                            ui.label(RichText::new(&overall_desc).font(mono(11.0_f32)).color(MUTED));
                        });
                    });

                    ui.add_space(14.0_f32);

                    // Large Progress Bar
                    let pb = egui::ProgressBar::new(overall_pct)
                        .show_percentage()
                        .fill(Color32::from_rgb(0xF5, 0xC0, 0x40))
                        .corner_radius(R_MD);
                    ui.add_sized(vec2(ui.available_width(), 22.0_f32), pb);

                    ui.add_space(16.0_f32);
                    ui.separator();
                    ui.add_space(10.0_f32);

                    // 4-Step Architecture Indicator
                    let steps = if ko {
                        [
                            ("1. 최신 릴리스 정보 대조 및 검증", overall_pct >= 0.15),
                            ("2. 고속 청크 패키지 다운로드", overall_pct >= 0.20),
                            ("3. 무결성 압축 해제 및 안전 임시 백업", overall_pct >= 0.80),
                            ("4. 동일 위치 안전 교체 (In-place Replace)", overall_pct >= 0.92),
                        ]
                    } else {
                        [
                            ("1. Release metadata verification", overall_pct >= 0.15),
                            ("2. Download package chunks", overall_pct >= 0.20),
                            ("3. Decompress and temporary backup", overall_pct >= 0.80),
                            ("4. Safe in-place file replacement", overall_pct >= 0.92),
                        ]
                    };

                    for (name, active) in steps {
                        ui.horizontal(|ui| {
                            if active {
                                ui.label(RichText::new("✔").color(OK).font(mono(11.0_f32)));
                                ui.label(RichText::new(name).color(INK).font(mono(10.5_f32)));
                            } else {
                                ui.label(RichText::new("○").color(DIM).font(mono(11.0_f32)));
                                ui.label(RichText::new(name).color(DIM).font(mono(10.5_f32)));
                            }
                        });
                    }

                    ui.add_space(14.0_f32);
                    Frame::new()
                        .fill(Color32::from_rgb(0x18, 0x18, 0x1C))
                        .stroke(Stroke::new(1.0_f32, LINE))
                        .corner_radius(R_MD)
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            let note = if ko {
                                "🔒 안전 보장: 사용자 작업 폴더(SavedFiles)는 100% 안전하게 격리 보존됩니다."
                            } else {
                                "🔒 SavedFiles directory is 100% preserved and untouched."
                            };
                            ui.label(RichText::new(note).font(mono(9.5_f32)).color(MUTED));
                        });
                } else {
                    let overall_res = self.updater.overall_result();
                    if let Some((false, err_msg)) = overall_res {
                        // Update Failed Error State
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("❌").size(26.0_f32).color(ERR));
                            ui.vertical(|ui| {
                                let fail_txt = if ko {
                                    "소프트웨어 업데이트 중 오류가 발생했습니다"
                                } else {
                                    "Update failed to complete"
                                };
                                ui.label(RichText::new(fail_txt).size(15.0_f32).strong().color(ERR));
                                ui.label(RichText::new(&err_msg).size(11.0_f32).color(Color32::from_rgb(0xF5, 0x90, 0x90)));
                            });
                        });

                        ui.add_space(14.0_f32);
                        let pb = egui::ProgressBar::new(1.0)
                            .show_percentage()
                            .fill(ERR)
                            .corner_radius(R_MD);
                        ui.add_sized(vec2(ui.available_width(), 18.0_f32), pb);

                        ui.add_space(14.0_f32);
                        Frame::new()
                            .fill(Color32::from_rgb(0x28, 0x10, 0x10))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x80, 0x20, 0x20)))
                            .corner_radius(R_MD)
                            .inner_margin(Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                let fail_sub = if ko {
                                    "인터넷 연결 또는 저장소 권한을 확인해주세요. 기존 작업 파일은 안전하게 보존되어 있습니다."
                                } else {
                                    "Check internet connection or permissions. Existing files are safe."
                                };
                                ui.label(RichText::new(fail_sub).font(mono(9.5_f32)).color(Color32::from_rgb(0xF5, 0xA0, 0xA0)));
                            });

                        ui.add_space(14.0_f32);
                        ui.horizontal(|ui| {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let btn_txt = if ko { "닫기" } else { "Close" };
                                let btn = egui::Button::new(RichText::new(btn_txt).font(mono(11.0_f32)).strong().color(INK))
                                    .fill(Color32::from_rgb(0x30, 0x30, 0x38))
                                    .corner_radius(R_MD)
                                    .min_size(vec2(100.0_f32, 32.0_f32));
                                if ui.add(btn).clicked() {
                                    close_requested = true;
                                }
                            });
                        });
                    } else {
                        // Update Completed Success State
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("✔").size(26.0_f32).color(OK));
                            ui.vertical(|ui| {
                                let comp_txt = if ko {
                                    "소프트웨어 최신 버전 교체가 성공적으로 완료되었습니다!"
                                } else {
                                    "Software update completed successfully!"
                                };
                                ui.label(RichText::new(comp_txt).size(15.0_f32).strong().color(OK));
                                let sub_txt = if ko {
                                    "동일 위치 안전 교체(In-place Replace) 방식으로 최신 프로그램 파일이 안전하게 갱신되었습니다."
                                } else {
                                    "App binaries updated to the latest release in-place."
                                };
                                ui.label(RichText::new(sub_txt).size(11.0_f32).color(MUTED));
                            });
                        });

                        ui.add_space(14.0_f32);
                        let pb = egui::ProgressBar::new(1.0)
                            .show_percentage()
                            .fill(OK)
                            .corner_radius(R_MD);
                        ui.add_sized(vec2(ui.available_width(), 18.0_f32), pb);

                        ui.add_space(14.0_f32);
                        Frame::new()
                            .fill(Color32::from_rgb(0x0C, 0x22, 0x16))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x1E, 0x54, 0x38)))
                            .corner_radius(R_MD)
                            .inner_margin(Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                let ok_sub = if ko {
                                    "작업 파일(SavedFiles) 및 개인 설정이 모두 완벽하게 보존되었습니다."
                                } else {
                                    "Projects and personal settings in SavedFiles are fully preserved."
                                };
                                ui.label(RichText::new(ok_sub).font(mono(9.5_f32)).color(Color32::from_rgb(0xA0, 0xE8, 0xC0)));
                            });

                        ui.add_space(14.0_f32);
                        ui.horizontal(|ui| {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let btn_txt = if ko { "확인 및 닫기" } else { "Close" };
                                let btn = egui::Button::new(RichText::new(btn_txt).font(mono(11.0_f32)).strong().color(BG))
                                    .fill(OK)
                                    .corner_radius(R_MD)
                                    .min_size(vec2(130.0_f32, 32.0_f32));
                                if ui.add(btn).clicked() {
                                    close_requested = true;
                                }
                            });
                        });
                    }
                }
            });
        if close_requested {
            is_open = false;
            self.updater.clear_results();
        }
        self.show_progress_modal = is_open;
    }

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
                        "🔄 최신 버전 정보 새로고침"
                    } else {
                        "🔄 Refresh Version Info"
                    };
                    if ui.add_enabled(!self.updater.is_checking, egui::Button::new(RichText::new(chk_lbl).font(mono(10.0_f32)))).clicked() {
                        actions.push(Action::CheckUpdates);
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
                                let is_from_custom = self.updater.custom_source(&e.meta.id).is_some();

                                let has_update = if let (Some(cur), Some(lat)) = (e.version.as_deref(), latest.as_deref()) {
                                    crate::updater::is_newer(lat, cur)
                                } else {
                                    false
                                };

                                let latest_str = if has_update {
                                    latest.as_deref().unwrap_or(cur_ver)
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
                                    if is_from_custom {
                                        ui.label(RichText::new(format!("v{latest_str} (내 깃허브)")).font(mono(10.0_f32)).strong().color(Color32::from_rgb(0x6A, 0xC4, 0xFF)));
                                    } else {
                                        ui.label(RichText::new(format!("v{latest_str}")).font(mono(10.5_f32)).strong().color(Color32::from_rgb(0xF5, 0xC0, 0x40)));
                                    }
                                } else {
                                    ui.label(RichText::new(format!("v{latest_str}")).font(mono(10.5_f32)).color(DIM));
                                }

                                if is_updating {
                                    let (p, desc) = self.updater.get_progress(&e.meta.id).unwrap_or((0.15, if ko { "업데이트 중...".to_string() } else { "Updating...".to_string() }));
                                    let pct_val = (p * 100.0) as u32;
                                    ui.label(RichText::new(format!("⏳ {pct_val}% · {desc}")).font(mono(10.0_f32)).color(Color32::from_rgb(0xF5, 0xC0, 0x40)));
                                } else if has_update {
                                    if is_from_custom {
                                        ui.label(RichText::new(if ko { "⚡ 내 깃허브 새 버전" } else { "⚡ My Repo Update" }).font(mono(10.0_f32)).strong().color(Color32::from_rgb(0x6A, 0xC4, 0xFF)));
                                    } else {
                                        ui.label(RichText::new(if ko { "⚡ 업데이트 가능" } else { "⚡ Available" }).font(mono(10.0_f32)).strong().color(Color32::from_rgb(0xF5, 0xC0, 0x40)));
                                    }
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
                                    let btn = egui::Button::new(RichText::new(if ko { "⚡ 지금 업데이트" } else { "⚡ Update" }).font(mono(10.0_f32)).strong().color(Color32::from_rgb(0x18, 0x12, 0x05)))
                                        .fill(Color32::from_rgb(0xF5, 0xC0, 0x40))
                                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0xFF, 0xD4, 0x60)));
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

                // --- 4. External AI Agent One-Click MCP Integration ---
                let ai_hdr = if ko {
                    "🔌 외부 IDE / AI 에이전트 MCP 브릿지"
                } else {
                    "🔌 EXTERNAL AI AGENT MCP BRIDGE"
                };
                ui.label(RichText::new(ai_hdr).font(mono(11.0_f32)).color(Color32::from_rgb(0x4C, 0xCE, 0xAC)));
                ui.add_space(2.0_f32);
                let n_apps = self.entries.len();
                let ai_sub = if ko {
                    format!("Cursor, Claude Desktop, Antigravity(.mcp.json) 등 외부 AI 도구들이 {n_apps}종 Craft 앱을 MCP 및 --bridge 모드로 직접 제어할 수 있도록 원클릭으로 자동 등록합니다.")
                } else {
                    format!("One-click auto-registration for Cursor, Claude Desktop, Antigravity (.mcp.json) to control {n_apps} Craft apps via MCP & --bridge mode.")
                };
                ui.label(RichText::new(ai_sub).size(10.0_f32).color(DIM));
                ui.add_space(6.0_f32);

                // Prominent One-Click Injection Card
                Frame::new()
                    .fill(Color32::from_rgb(0x13, 0x1A, 0x26))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x23, 0x3E, 0x62)))
                    .corner_radius(8.0_f32)
                    .inner_margin(Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let btn_title = if ko {
                                format!("Cursor / Claude / Antigravity에 {n_apps}종 Craft 앱 연동 설정 자동 주입")
                            } else {
                                format!("Auto-Inject {n_apps} Craft Apps MCP Bridge to Cursor / Claude / Antigravity")
                            };
                            let btn_tip = if ko {
                                format!("클릭 시 PC에 설치된 Cursor(%USERPROFILE%\\.cursor\\mcp.json), Claude Desktop(%APPDATA%\\Claude), Antigravity(.mcp.json)에 {n_apps}종 앱의 고유 포트(49152~)와 보안 토큰이 포함된 --bridge 설정을 즉시 병합 주입합니다.")
                            } else {
                                "Merges MCP bridge settings with ports and security token into Cursor, Claude Desktop, and Antigravity.".to_string()
                            };

                            let inject_btn = egui::Button::new(
                                RichText::new(format!("🚀 {btn_title}"))
                                    .font(mono(11.0_f32))
                                    .strong()
                                    .color(Color32::from_rgb(0x10, 0x18, 0x20)),
                            )
                            .fill(Color32::from_rgb(0x50, 0xFA, 0x9E))
                            .corner_radius(6.0_f32);

                            if ui.add(inject_btn).on_hover_text(&btn_tip).clicked() {
                                let reports = crate::mcp_config_gen::sync_all_ai_mcp_configs(
                                    &self.entries,
                                    Some(&self.saves_dir),
                                );
                                let successes: Vec<_> = reports.iter().filter(|r| r.success).collect();
                                if !successes.is_empty() {
                                    let toast_msg = if ko {
                                        "성공적으로 연동되었습니다!"
                                    } else {
                                        "Successfully connected!"
                                    };
                                    self.toast(toast_msg, OK);
                                } else {
                                    let err_msg = if ko {
                                        "연동 실패: 대상 설정 파일을 생성하거나 수정하지 못했습니다."
                                    } else {
                                        "Connection failed: Unable to update target configuration files."
                                    };
                                    self.toast(err_msg, ERR);
                                }
                            }
                        });
                        ui.add_space(3.0_f32);
                        let desc_lbl = if ko {
                            "💡 기존 사용자의 타사 MCP 설정은 100% 안전하게 보존되며, Craft 앱의 고유 포트와 보안 토큰이 최신 경로로 등록됩니다."
                        } else {
                            "💡 Preserves your existing custom MCP servers and registers Craft apps with unique ports (49152+) and security token."
                        };
                        ui.label(RichText::new(desc_lbl).font(mono(9.5_f32)).color(MUTED));
                    });

                ui.add_space(6.0_f32);

                // Collapsible Individual AI Client Management
                let detail_lbl = if ko {
                    "▶ 세부 AI 클라이언트 상태 및 개별 설정"
                } else {
                    "▶ Detailed AI Client Status & Settings"
                };
                egui::CollapsingHeader::new(RichText::new(detail_lbl).font(mono(10.0_f32)).color(MUTED))
                    .default_open(false)
                    .show(ui, |ui| {
                        ui.add_space(4.0_f32);
                        for &client in &crate::ai_connect::Client::ALL {
                            ui.horizontal(|ui| {
                                let is_installed = client.is_present();
                                let count = crate::ai_connect::status(client).unwrap_or(0);

                                let badge = if count > 0 {
                                    RichText::new(format!("● {count}개 연결됨")).font(mono(9.5_f32)).color(OK)
                                } else if is_installed {
                                    RichText::new("○ 대기 중").font(mono(9.5_f32)).color(MUTED)
                                } else {
                                    RichText::new("미설치").font(mono(9.5_f32)).color(DIM)
                                };

                                ui.label(RichText::new(client.label()).font(mono(10.0_f32)).color(INK));
                                ui.label(badge);

                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if count > 0 {
                                        let disc_txt = if ko { "연결 해제" } else { "Disconnect" };
                                        if ui.small_button(disc_txt).clicked() {
                                            match crate::ai_connect::disconnect(client) {
                                                Ok(n) => self.toast(format!("{}에서 {n}개 도구 연결을 해제했습니다.", client.label()), MUTED),
                                                Err(e) => self.toast(format!("해제 실패: {e}"), ERR),
                                            }
                                        }
                                    } else {
                                        let conn_txt = if ko { "개별 연결" } else { "Connect" };
                                        if ui.small_button(conn_txt).clicked() {
                                            match crate::ai_connect::connect(client, &self.entries) {
                                                Ok(n) => self.toast(format!("{}에 {n}개 앱 도구 등록 완료! 앱을 재시작하면 인식됩니다.", client.label()), OK),
                                                Err(e) => self.toast(format!("연결 실패: {e}"), ERR),
                                            }
                                        }
                                    }
                                });
                            });
                            ui.add_space(2.0_f32);
                        }

                        ui.add_space(4.0_f32);
                        ui.horizontal(|ui| {
                            let copy_btn_txt = if ko { "📋 MCP JSON 복사 (기타 AI 클라이언트용)" } else { "📋 Copy MCP JSON" };
                            if ui
                                .button(copy_btn_txt)
                                .on_hover_text(if ko {
                                    "Windsurf, Cline 등 기타 AI 클라이언트 설정에 붙여넣을 수 있는 JSON을 복사합니다."
                                } else {
                                    "Copy MCP JSON config for Windsurf, Cline or other AI clients."
                                })
                                .clicked()
                            {
                                let json = crate::ai_connect::mcp_json_string(&self.entries);
                                ctx.copy_text(json);
                                let msg = if ko {
                                    "클립보드에 MCP 설정 JSON이 복사되었습니다!"
                                } else {
                                    "MCP JSON copied to clipboard!"
                                };
                                self.toast(msg, OK);
                            }
                        });
                    });

                ui.add_space(8.0_f32);
                ui.separator();
                ui.add_space(8.0_f32);

                // --- 5. AI Copilot Companion Settings ---
                let comp_hdr = if ko { "💬 앱 내장 AI 어시스턴트 (런처 우측 하단 위젯)" } else { "💬 IN-APP AI ASSISTANT (DOCK WIDGET)" };
                ui.label(RichText::new(comp_hdr).font(mono(10.5_f32)).color(Color32::from_rgb(0x68, 0x98, 0xFF)));
                ui.add_space(2.0_f32);
                let auto_show_lbl = if ko { "프로그램 실행 시 우측 하단 AI 위젯 자동 표시" } else { "Auto-show docked AI widget when launching app" };
                if ui.checkbox(&mut self.state.auto_show_companion, auto_show_lbl).changed() {
                    for c in self.companions.values_mut() {
                        c.auto_show_on_launch = self.state.auto_show_companion;
                    }
                }
                ui.add_space(4.0_f32);

                // AI Provider Selector (Gemini, Claude, OpenAI Codex, Ollama)
                let mut cur_prov = crate::companion::AiProvider::from_u8(self.state.ai_provider);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(if ko { "AI 모델 선택:" } else { "AI Provider:" }).font(mono(9.5_f32)).color(MUTED));
                    let prev = cur_prov;
                    egui::ComboBox::from_id_salt("companion_provider_select")
                        .selected_text(RichText::new(cur_prov.label()).font(mono(9.5_f32)).color(Color32::from_rgb(0x68, 0x98, 0xFF)))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut cur_prov, crate::companion::AiProvider::Gemini, "Google Gemini (추천/무료)");
                            ui.selectable_value(&mut cur_prov, crate::companion::AiProvider::Claude, "Anthropic Claude");
                            ui.selectable_value(&mut cur_prov, crate::companion::AiProvider::OpenAi, "OpenAI Codex / ChatGPT");
                            ui.selectable_value(&mut cur_prov, crate::companion::AiProvider::Ollama, "Ollama (로컬 오프라인)");
                        });
                    if cur_prov != prev {
                        self.state.ai_provider = cur_prov.to_u8();
                        for c in self.companions.values_mut() {
                            c.provider = cur_prov;
                        }
                    }
                });
                ui.add_space(4.0_f32);

                ui.horizontal(|ui| {
                    let key_lbl = match cur_prov {
                        crate::companion::AiProvider::Claude => "Claude Key:",
                        crate::companion::AiProvider::OpenAi => "OpenAI Key:",
                        crate::companion::AiProvider::Ollama => "Ollama Host:",
                        _ => "Gemini Key:",
                    };
                    ui.label(RichText::new(key_lbl).font(mono(9.5_f32)).color(MUTED));
                    let is_pwd = cur_prov != crate::companion::AiProvider::Ollama;
                    let avail_w = ui.available_width() - 8.0_f32;
                    let api_edit = ui.add(
                        TextEdit::singleline(&mut self.state.gemini_api_key)
                            .password(is_pwd)
                            .desired_width(avail_w)
                            .hint_text(if cur_prov == crate::companion::AiProvider::Ollama {
                                "http://localhost:11434"
                            } else if ko {
                                "선택 사항 (API Key 입력 시 기능 활성화)"
                            } else {
                                "Optional API Key"
                            }),
                    );
                    if api_edit.changed() {
                        for c in self.companions.values_mut() {
                            c.api_key = self.state.gemini_api_key.clone();
                        }
                    }
                });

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
                        let (d, o) = crate::assoc::register_all(&self.entries);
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
}
