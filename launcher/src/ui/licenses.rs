//! Suite license viewer and local full-text notices.

use super::*;

const BUNDLED: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/licenses.rs"));

impl Launcher {
    pub(super) fn show_license(&mut self, id: &str) {
        let Some(meta) = self.registry.apps.iter().find(|m| m.id == id) else {
            return;
        };
        let dir = self
            .entries
            .iter()
            .find(|e| e.meta.id == meta.id)
            .map(|e| e.dir.clone())
            .unwrap_or_else(|| self.apps_dir.join(&meta.id));
        let label = meta.license_label();
        let text = Self::load_license_text(self.is_ko(), &self.exe_dir, &meta.id, label, &dir);
        self.license_modal = Some((meta.name(), label.to_owned(), meta.repo.clone(), text));
    }

    pub(super) fn show_studio_license(&mut self) {
        let text = format!(
            "{}\n\n{}",
            include_str!("../../../LICENSE"),
            include_str!("../../../THIRD_PARTY_NOTICES.md")
        );
        self.license_modal = Some((
            "ArtCraft Studio".into(),
            "Apache-2.0".into(),
            format!("https://github.com/{}", crate::updater::SUITE_REPO),
            text,
        ));
    }

    pub(super) fn license_page(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let ko = self.is_ko();
        ui.horizontal_wrapped(|ui| {
            ui.heading(
                RichText::new(if ko { "라이선스" } else { "Licenses" })
                    .size(24.0)
                    .color(INK),
            );
            ui.add_space(10.0);
            ui.add(
                TextEdit::singleline(&mut self.search)
                    .desired_width(215.0)
                    .margin(Margin::symmetric(10, 7))
                    .hint_text(if ko {
                        "앱 또는 라이선스 검색"
                    } else {
                        "Search apps or licenses"
                    }),
            );
        });
        let query = self.search.trim().to_lowercase();
        ui.add_space(6.0);
        ui.label(
            RichText::new(if ko {
                "설치하지 않은 앱의 라이선스와 고지도 오프라인에서 읽을 수 있습니다."
            } else {
                "License texts and notices are available offline, even before installation."
            })
            .color(MUTED),
        );
        ui.add_space(16.0);
        Frame::new()
            .fill(BRAND_SOFT)
            .inner_margin(Margin::same(14))
            .corner_radius(R_MD)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("ArtCraft Studio").strong().size(16.0).color(INK));
                    ui.label(RichText::new("Apache-2.0").color(MUTED));
                    if link(
                        ui,
                        if ko {
                            "런처 라이선스 및 전체 고지 보기"
                        } else {
                            "Launcher license and notices"
                        },
                    )
                    .clicked()
                    {
                        actions.push(Action::StudioLicense);
                    }
                });
            });
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            for (label, dir) in [
                (if ko { "앱 폴더" } else { "Apps" }, &self.apps_dir),
                (if ko { "수정본 폴더" } else { "Custom apps" }, &self.custom_apps_dir),
                (
                    if ko { "라이선스 폴더" } else { "Licenses folder" },
                    &self.exe_dir.join("LICENSES"),
                ),
            ] {
                if dir.is_dir() && link(ui, label).clicked() {
                    actions.push(Action::Folder(dir.clone()));
                }
            }
        });
        ui.add_space(10.0);
        ScrollArea::vertical()
            .id_salt("all_licenses")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut hits = 0;
                for m in &self.registry.apps {
                    let name = m.name();
                    let license = m.license_label();
                    if !format!("{name} {license} {}", m.repo).to_lowercase().contains(&query) {
                        continue;
                    }
                    hits += 1;
                    let installed = self.entries.iter().any(|e| e.meta.id == m.id && self.installed(e));
                    let status = match (ko, m.windows_only && !cfg!(windows), installed) {
                        (true, true, _) => "Windows 전용",
                        (false, true, _) => "Windows only",
                        (true, _, true) => "설치됨",
                        (false, _, true) => "Installed",
                        (true, ..) => "미설치",
                        (false, ..) => "Not installed",
                    };
                    ui.push_id(&m.id, |ui| {
                        let wide = ui.available_width() >= 740.0;
                        let width = ui.available_width();
                        ui.horizontal(|ui| {
                            ui.set_height(if wide { 42.0 } else { 56.0 });
                            number_badge(ui, m.order, hex(&m.accent));
                            let block = if wide { (width * 0.23).min(260.0) } else { width - 150.0 };
                            ui.allocate_ui_with_layout(vec2(block, 36.0), Layout::top_down(Align::Min), |ui| {
                                ui.set_width(block);
                                ui.spacing_mut().item_spacing.y = 3.0;
                                ui.label(RichText::new(name).strong().size(13.5).color(INK));
                                ui.label(
                                    RichText::new(status)
                                        .size(11.0)
                                        .color(if installed { OK } else { MUTED }),
                                );
                                if !wide && link(ui, license).clicked() {
                                    actions.push(Action::ViewLicense(m.id.clone()));
                                }
                            });
                            if wide {
                                ui.allocate_ui_with_layout(
                                    vec2((width * 0.30).min(350.0), 24.0),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        ui.set_min_width((width * 0.27).min(345.0));
                                        if link(ui, license).clicked() {
                                            actions.push(Action::ViewLicense(m.id.clone()));
                                        }
                                    },
                                );
                                if link(ui, m.repo.trim_start_matches("https://github.com/")).clicked() {
                                    actions.push(Action::Url(m.repo.clone()));
                                }
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if secondary_button(ui, if ko { "전문 보기" } else { "Read license" }, vec2(90.0, 28.0))
                                    .clicked()
                                {
                                    actions.push(Action::ViewLicense(m.id.clone()));
                                }
                            });
                        });
                        ui.separator();
                    });
                }
                if hits == 0 {
                    ui.label(if ko {
                        "검색 결과가 없습니다."
                    } else {
                        "No matches."
                    });
                }
            });
    }

    pub(super) fn license_viewer_window(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let Some((name, lic_label, repo, text)) = self.license_modal.clone() else {
            return;
        };
        let ko = self.is_ko();
        let mut open = true;
        let title = if ko {
            format!("📜  {name} — 오픈소스 라이선스")
        } else {
            format!("📜  {name} — Open-Source License")
        };
        egui::Window::new(title)
            .id(Id::new("license_viewer_modal"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(660.0_f32)
            .default_height(500.0_f32)
            .anchor(Align2::CENTER_CENTER, vec2(0.0_f32, 0.0_f32))
            .frame(
                Frame::window(&ctx.style())
                    .fill(PANEL)
                    .stroke(Stroke::new(1.0_f32, LINE))
                    .corner_radius(R_LG)
                    .inner_margin(Margin::same(18)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&name).size(15.0_f32).strong().color(INK));
                    ui.add_space(6.0_f32);
                    ui.label(RichText::new(&lic_label).font(mono(11.5_f32)).strong().color(BRAND));
                });
                ui.label(RichText::new(&repo).font(mono(10.5_f32)).color(DIM));
                ui.add_space(8.0_f32);
                ui.separator();
                ui.add_space(8.0_f32);

                ScrollArea::vertical()
                    .max_height(360.0_f32)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let mut ro = text.as_str();
                        ui.add_sized(
                            vec2(ui.available_width(), 350.0_f32),
                            TextEdit::multiline(&mut ro)
                                .font(mono(10.5_f32))
                                .text_color(INK)
                                .interactive(true),
                        );
                    });

                ui.add_space(10.0_f32);
                ui.horizontal(|ui| {
                    let gh_btn = if ko {
                        "🌐 GitHub 원본 저장소 열기"
                    } else {
                        "🌐 Open GitHub Repository"
                    };
                    if secondary_button(ui, gh_btn, vec2(0.0_f32, 32.0_f32)).clicked() {
                        actions.push(Action::Url(repo.clone()));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let close_btn = if ko { "닫기" } else { "Close" };
                        if primary_button(ui, close_btn, BRAND, vec2(76.0_f32, 32.0_f32)).clicked() {
                            self.license_modal = None;
                        }
                    });
                });
            });
        if !open {
            self.license_modal = None;
        }
    }

    fn load_license_text(ko: bool, exe_dir: &Path, id: &str, lic_label: &str, app_dir: &Path) -> String {
        let mut out = String::new();
        let summary = if id == "solidcraft" {
            if ko {
                "• 코드 라이선스: MIT 또는 Apache-2.0 중 선택 가능 (개인·기업 상업적 사용/수정/재배포 허용)\n\
                 • 브랜드 라이선스(LICENSE-BRAND): SolidCraft 이름·로고·앱 아이콘·UI 아이콘 아트워크는 별도 브랜드 조항이 적용됩니다.\n\
                 • 재배포 시 원저작자 저작권 고지, LICENSE-MIT / LICENSE-APACHE / NOTICE 파일을 유지해야 합니다."
            } else {
                "• Code license: Dual-licensed under MIT OR Apache-2.0 (free for personal & commercial use).\n\
                 • Brand license (LICENSE-BRAND): SolidCraft name, logo, app icon, and UI icon artwork are covered separately.\n\
                 • Redistribution must retain copyright notices, LICENSE-MIT / LICENSE-APACHE, and NOTICE files."
            }
        } else if lic_label == "MS-PL" {
            if ko {
                "Microsoft Public License (MS-PL)\n배포할 때 기존 저작권, 특허, 상표 및 출처 고지를 유지해야 합니다. 소스는 MS-PL 전문을 포함해 같은 라이선스로, 실행 파일은 MS-PL에 부합하는 조건으로 배포해야 합니다."
            } else {
                "Microsoft Public License (MS-PL)\nRetain existing copyright, patent, trademark and attribution notices. Distribute source under MS-PL with the full license and binaries under compatible terms."
            }
        } else if lic_label == "MIT" {
            if ko {
                "• 라이선스: MIT License (개인·기업 상업적 사용, 수정, 재배포 무료 허용)\n\
                 • 의무 사항: 복사·재배포 시 원저작자 저작권 표시와 MIT 라이선스 전문을 함께 포함해야 합니다."
            } else {
                "• License: MIT License (free for personal & commercial use, modification, and redistribution).\n\
                 • Condition: Include the copyright notice and MIT permission notice in all copies."
            }
        } else if ko {
            "• 라이선스: MIT OR Apache-2.0 듀얼 라이선스 (둘 중 하나를 선택해 적용 가능)\n\
             • 개인·기업 상업적 사용, 수정, 재배포가 모두 무료로 허용되며 Apache-2.0은 명시적 특허 라이선스를 포함합니다.\n\
             • 재배포 시 저작권 표시, LICENSE 전문 및 NOTICE 파일을 함께 포함해야 합니다."
        } else {
            "• License: Dual-licensed under MIT OR Apache-2.0 (at your option).\n\
             • Free for personal & commercial use, modification, and redistribution; Apache-2.0 includes an explicit patent grant.\n\
             • Retain copyright notices, LICENSE files, and NOTICE when redistributing."
        };
        out.push_str(summary);
        out.push_str("\n\n");

        let lic_dirs = [
            exe_dir.join("LICENSES"),
            exe_dir.join("../Resources/LICENSES"),
            exe_dir.join("licenses"),
        ];
        let mut sections: Vec<(String, String)> = Vec::new();
        let candidates = [
            "LICENSE-MIT",
            "LICENSE-APACHE",
            "LICENSE-BRAND",
            "LICENSE",
            "LICENSE.txt",
            "NOTICE",
        ];
        for fname in candidates {
            let mut found: Option<String> = None;
            let p1 = app_dir.join(fname);
            if p1.is_file() {
                found = std::fs::read_to_string(&p1).ok();
            }
            if found.is_none() {
                for ld in &lic_dirs {
                    let p2 = ld.join(format!("{id}-{fname}"));
                    if p2.is_file() {
                        found = std::fs::read_to_string(&p2).ok();
                        break;
                    }
                }
            }
            if let Some(content) = found {
                let trimmed = content.trim();
                if !trimmed.is_empty() {
                    sections.push((fname.to_string(), trimmed.to_string()));
                }
            }
        }

        // The app can be uninstalled or the EXE copied without its LICENSES folder.
        let prefix = format!("{id}-");
        for &(file, body) in BUNDLED {
            if let Some(title) = file.strip_prefix(&prefix) {
                if !sections.iter().any(|(key, _)| key == title) {
                    sections.push((title.to_string(), body.to_string()));
                }
            }
        }

        if sections.is_empty() {
            if ko {
                out.push_str("(로컬 앱 폴더에서 라이선스 원문 파일을 찾지 못했습니다. 아래 'GitHub 저장소 열기' 버튼으로 원본 저장소의 LICENSE 파일을 확인하세요.)");
            } else {
                out.push_str("(No local LICENSE file found in the app directory. Click 'Open GitHub Repo' below to view the upstream LICENSE.)");
            }
        } else {
            for (title, body) in sections {
                out.push_str(&format!(
                    "==================== {title} ====================\n{body}\n\n"
                ));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_notices_cover_every_app() {
        let reg: Registry = serde_json::from_str(include_str!("../../../registry.json")).unwrap();
        let empty = tempfile::tempdir().unwrap();
        for meta in reg.apps {
            let text = Launcher::load_license_text(false, empty.path(), &meta.id, meta.license_label(), empty.path());
            assert!(text.contains("=== LICENSE"), "{}", meta.id);
            assert!(!text.contains("No local LICENSE"));
        }
    }

    #[test]
    fn external_apps_show_the_full_license_even_when_uninstalled() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let reg: Registry = serde_json::from_str(include_str!("../../../registry.json")).unwrap();
        for (id, label, file) in [
            ("subtitleedit", "MIT", "subtitleedit-LICENSE"),
            ("screentogif", "MS-PL", "screentogif-LICENSE.txt"),
        ] {
            let app = reg.apps.iter().find(|app| app.id == id).unwrap();
            assert_eq!(app.license_label(), label);
            assert_eq!(apps::get_app_control_port(id), None);
            let original = std::fs::read_to_string(root.join("licenses").join(file)).unwrap();
            assert!(!original.trim().is_empty());
            for ko in [true, false] {
                let text = Launcher::load_license_text(ko, root, id, label, &root.join("absent"));
                assert!(text.contains(original.trim()));
                assert!(!text.contains("Apache-2.0"));
            }
        }
    }
}
