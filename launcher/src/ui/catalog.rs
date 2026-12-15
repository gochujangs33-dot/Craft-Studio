//! On-demand installs. Track IDs across rescans, and never launch apps as a side effect.
use super::*;
use std::collections::{HashSet, VecDeque};

#[derive(Default)]
pub(super) struct InstallQueue {
    selected: HashSet<String>,
    pending: VecDeque<String>,
    active: HashSet<String>,
    failed: HashMap<String, String>,
    completed: usize,
}

impl InstallQueue {
    fn busy(&self, id: &str) -> bool {
        self.active.contains(id) || self.pending.iter().any(|key| key == id)
    }

    pub(super) fn running(&self) -> bool {
        !self.pending.is_empty() || !self.active.is_empty()
    }

    fn enqueue(&mut self, ids: Vec<String>) {
        if !self.running() {
            self.completed = 0;
        }
        for id in ids {
            if !self.busy(&id) {
                self.selected.remove(&id);
                self.failed.remove(&id);
                self.pending.push_back(id);
            }
        }
    }

    fn next(&mut self) -> Option<String> {
        if self.active.len() >= 2 {
            return None;
        }
        let id = self.pending.pop_front()?;
        self.active.insert(id.clone());
        Some(id)
    }

    pub(super) fn finish(&mut self, id: &str, success: bool, msg: &str) {
        if self.active.remove(id) {
            self.completed += 1;
            if !success {
                self.failed.insert(id.to_owned(), msg.to_owned());
                self.selected.insert(id.to_owned());
            }
        }
    }
}

impl Launcher {
    pub(super) fn installed(&self, e: &AppEntry) -> bool {
        !self.is_disabled(&e.meta.id)
            && !self.installs.busy(&e.meta.id)
            && (e.exe.is_some() || (e.meta.web_app && self.state.web_shortcuts.contains(&e.meta.id)))
    }

    pub(super) fn installed_count(&self) -> usize {
        self.entries.iter().filter(|e| self.installed(e)).count()
    }

    pub(super) fn enqueue_installs(&mut self, ids: Vec<String>) {
        if self.self_updating {
            return;
        }
        let targets = ids
            .into_iter()
            .filter(|id| {
                self.entries.iter().any(|e| e.meta.id == *id && !self.installed(e)) && !self.updater.is_updating(id)
            })
            .collect();
        self.installs.enqueue(targets);
        self.start_queued_installs();
    }

    pub(super) fn start_queued_installs(&mut self) {
        while let Some(id) = self.installs.next() {
            let Some(e) = self.entries.iter().find(|e| e.meta.id == id) else {
                let message = if self.is_ko() {
                    "목록에서 사라진 앱입니다."
                } else {
                    "App no longer listed"
                };
                self.installs.finish(&id, false, message);
                continue;
            };
            // Re-enable a local custom build or web shortcut without overwriting files.
            if e.exe.as_ref().is_some_and(|path| path.exists()) || e.meta.web_app {
                if e.meta.web_app && e.exe.is_none() {
                    self.state.web_shortcuts.insert(id.clone());
                }
                self.state.disabled_apps.remove(&id);
                self.installs.finish(&id, true, "");
                if e.exe.is_some() && !cfg!(test) {
                    let _ = crate::assoc::register_all(&self.active_entries());
                }
                continue;
            }
            let repo = self.state.custom_repos.get(&id).unwrap_or(&e.meta.repo);
            let dir = self.apps_dir.join(&id);
            if let Err(err) = std::fs::create_dir_all(&dir) {
                self.installs.finish(&id, false, &err.to_string());
                continue;
            }
            self.updater
                .update_app(&id, repo, &dir, crate::updater::UpdateSource::Mine);
        }
    }

    fn catalog_choices(&self) -> (Vec<usize>, HashSet<String>, Vec<String>) {
        let missing: Vec<_> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| !self.installed(e))
            .map(|(i, _)| i)
            .collect();
        let mut eligible = HashSet::new();
        let mut all = Vec::new();
        for &i in &missing {
            let id = &self.entries[i].meta.id;
            if !self.installs.busy(id) && !self.updater.is_updating(id) && !self.self_updating {
                eligible.insert(id.clone());
                // A deliberate uninstall is restored only with an explicit selection.
                if !self.is_disabled(id) {
                    all.push(id.clone());
                }
            }
        }
        (missing, eligible, all)
    }

    pub(super) fn catalog_view(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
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
                        ui.set_height(38.0);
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
                        ui.allocate_ui_with_layout(vec2(width, 38.0), Layout::top_down(Align::Min), |ui| {
                            ui.set_width(width);
                            ui.spacing_mut().item_spacing.y = 3.0;
                            ui.add(egui::Label::new(RichText::new(name).strong().size(14.0).color(INK)).truncate());
                            let detail = m.tagline(&self.state.language);
                            ui.add(egui::Label::new(RichText::new(detail).size(12.0).color(MUTED)).truncate())
                                .on_hover_text(m.description(&self.state.language));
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

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (tempfile::TempDir, Launcher) {
        let base = tempfile::tempdir().unwrap();
        let dir = base.path().join("portable");
        std::fs::create_dir_all(&dir).unwrap();
        let mut registry: serde_json::Value = serde_json::from_str(include_str!("../../../registry.json")).unwrap();
        for app in registry["apps"].as_array_mut().unwrap() {
            let id = format!("test-{}", app["id"].as_str().unwrap());
            app["id"] = id.clone().into();
            app["prefix"] = id.clone().into();
            app["name"] = id.into();
        }
        std::fs::write(dir.join("registry.json"), registry.to_string()).unwrap();
        let launcher = Launcher::from_local(&egui::Context::default(), dir, vec![], State::default());
        (base, launcher)
    }

    #[test]
    fn first_run_and_bulk_choices_respect_platform_existing_and_blocked() {
        let (_root, mut app) = fixture();
        assert!(app.tab == Tab::Available);
        let total = if cfg!(windows) { 21 } else { 20 };
        assert_eq!(app.catalog_choices().2.len(), total);
        assert_eq!(app.installed_count(), 0);
        assert!(app.update_repos().is_empty());
        assert!(!app.updater.has_active_updates());
        app.entries[0].exe = Some("existing".into());
        app.state.disabled_apps.insert(app.entries[1].meta.id.clone());
        let (missing, eligible, all) = app.catalog_choices();
        assert_eq!(app.installed_count(), 1);
        assert_eq!(missing.len(), total - 1);
        assert_eq!(all.len(), total - 2);
        assert!(!eligible.contains(&app.entries[0].meta.id));
        assert!(eligible.contains(&app.entries[1].meta.id));
        assert!(!all.contains(&app.entries[1].meta.id));
        app.enqueue_installs(vec!["test-cutcraft".into()]);
        assert_eq!(app.installed_count(), 2);
        assert!(!app.updater.has_active_updates());
        assert!(!app.installs.running());
        assert_eq!(app.visible().len(), 2);
    }

    #[test]
    fn uninstall_preserves_custom_build_and_projects_then_restores_without_download() {
        let (_root, mut app) = fixture();
        let id = "test-photocraft";
        let official = app.apps_dir.join(id);
        let custom = app.custom_apps_dir.join(id);
        let projects = app.saves_dir.join(id);
        for folder in [&official, &custom, &projects] {
            std::fs::create_dir_all(folder).unwrap();
        }
        let saved = projects.join("작업 파일.psd");
        std::fs::write(&saved, b"preserve").unwrap();
        #[cfg(target_os = "macos")]
        let binary = {
            use std::os::unix::fs::PermissionsExt;
            let bundle = custom.join("test-photocraft.app");
            std::fs::create_dir_all(bundle.join("Contents/MacOS")).unwrap();
            std::fs::write(bundle.join("Contents/Info.plist"), "test").unwrap();
            let path = bundle.join("Contents/MacOS/test-photocraft");
            std::fs::write(&path, "custom").unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            bundle
        };
        #[cfg(not(target_os = "macos"))]
        let binary = {
            let path = custom.join("test-photocraft.exe");
            std::fs::write(&path, "custom").unwrap();
            path
        };
        app.entries = apps::scan(&app.registry, &app.apps_dir, &app.exe_dir, &app.saves_dir);
        assert!(app.entries[0].is_custom_mod);
        assert_eq!(app.entries[0].exe.as_ref(), Some(&binary));
        app.perform_uninstall(id);
        assert!(!official.exists());
        assert!(binary.exists());
        assert_eq!(std::fs::read(&saved).unwrap(), b"preserve");
        assert!(app.is_disabled(id));
        assert!(!app.catalog_choices().2.iter().any(|s| s == id));
        app.enqueue_installs(vec![id.to_string()]);
        assert!(app.installed(&app.entries[0]));
        assert!(!app.can_update(&app.entries[0]));
        assert!(!app.updater.has_active_updates());
    }

    #[test]
    fn catalog_and_licenses_render_in_both_languages() {
        let (_root, mut app) = fixture();
        let ctx = egui::Context::default();
        apply(&ctx);
        // Recreate icon handles on this context, rather than reusing a different texture manager.
        app.icons.clear();
        for lang in ["ko", "en"] {
            app.state.language = lang.into();
            for width in [440.0, 920.0, 1520.0] {
                for tab in [Tab::Available, Tab::Licenses, Tab::Launcher] {
                    let raw = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 650.0))),
                        ..Default::default()
                    };
                    let mut actions = Vec::new();
                    let frame = ctx.run(raw, |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| match tab {
                            Tab::Available => app.catalog_view(ui, &mut actions),
                            Tab::Licenses => app.license_page(ui, &mut actions),
                            Tab::Launcher => app.launcher_view(ui, &mut actions),
                        });
                    });
                    assert!(!frame.shapes.is_empty());
                    assert!(actions.is_empty());
                }
            }
        }
        assert!(!app.updater.has_active_updates());
    }

    #[test]
    fn opening_a_file_cannot_start_an_unselected_download() {
        let (_root, mut app) = fixture();
        app.open_file(&egui::Context::default(), Path::new("example.psd"));
        assert!(!app.updater.has_active_updates());
        assert!(app.toasts.last().is_some_and(|(_, color, _)| *color == ERR));
    }

    #[test]
    fn limits_concurrency_deduplicates_and_allows_retries() {
        let mut queue = InstallQueue::default();
        queue.enqueue(vec!["a".into(), "b".into(), "a".into(), "c".into()]);
        assert_eq!(queue.next().as_deref(), Some("a"));
        assert_eq!(queue.next().as_deref(), Some("b"));
        assert!(queue.next().is_none());
        queue.finish("b", false, "offline");
        assert_eq!(queue.next().as_deref(), Some("c"));
        assert!(queue.selected.contains("b"));
        queue.enqueue(vec!["b".into()]);
        assert!(!queue.failed.contains_key("b"));
        queue.finish("a", true, "");
        assert_eq!(queue.next().as_deref(), Some("b"));
    }
}
