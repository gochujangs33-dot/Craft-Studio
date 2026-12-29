use super::*;

#[derive(Default)]
pub(super) struct Locations {
    ids: Vec<String>,
    roots: HashMap<String, PathBuf>,
    relocate: bool,
    copying: Option<std::thread::JoinHandle<std::io::Result<()>>>,
    error: Option<String>,
}

impl Launcher {
    pub(super) fn choose_locations(&mut self, ids: Vec<String>, relocate: bool) {
        if !self.locations.ids.is_empty() {
            return;
        }
        let roots: HashMap<_, _> = self
            .entries
            .iter()
            .filter(|e| {
                ids.contains(&e.meta.id)
                    && !e.meta.web_app
                    && !e.is_custom_mod
                    && (relocate || e.exe.is_none())
            })
            .map(|e| {
                (
                    e.meta.id.clone(),
                    self.state
                        .install_roots
                        .get(&e.meta.id)
                        .unwrap_or(&self.apps_dir)
                        .clone(),
                )
            })
            .collect();
        if roots.is_empty() {
            if !relocate {
                self.enqueue_installs(ids);
            }
            return;
        }
        self.locations = Locations {
            ids,
            roots,
            relocate,
            ..Default::default()
        };
    }

    fn accept_locations(&mut self) -> Result<(), String> {
        let ko = self.is_ko();
        let mut next = self.state.install_roots.clone();
        for (id, root) in &self.locations.roots {
            let e = self
                .entries
                .iter()
                .find(|e| e.meta.id == *id)
                .ok_or_else(|| id.clone())?;
            let target = root.join(id);
            let custom = root != &self.apps_dir;
            if !custom && !root.exists() {
                std::fs::create_dir_all(root).map_err(|err| err.to_string())?;
            }
            if self.updater.is_updating(id)
                || self.runner.is_running(id)
                || self.studio.busy_for(id)
                || !root.is_absolute()
                || !root.is_dir()
                || !apps::is_dir_writable(root)
                || (target.exists() && !apps::direct_install_dir(&target, id))
                || (custom && target.exists() && !apps::owned_install(&target, id))
                || apps::overlaps(&target, &self.saves_dir)
                || apps::overlaps(&target, &self.custom_apps_dir)
                || apps::overlaps(&target, &self.ai_root())
                || self
                    .entries
                    .iter()
                    .any(|other| other.meta.id != *id && apps::overlaps(&target, &other.dir))
                || self
                    .locations
                    .roots
                    .iter()
                    .any(|(k, p)| k != id && apps::overlaps(&target, &p.join(k)))
            {
                let msg = if ko {
                    "실행 상태, 폴더 중복 또는 쓰기 권한을 확인하세요"
                } else {
                    "Check running apps, folder conflicts and write access"
                };
                return Err(format!("{msg} · {}", target.display()));
            }
            if self.locations.relocate {
                if e.is_custom_mod
                    || apps::overlaps(&target, &e.dir)
                    || e.exe.as_ref().is_none_or(|p| !p.starts_with(&e.dir))
                {
                    return Err(if ko {
                        "현재 폴더와 겹치지 않는 위치를 선택하세요. 시스템 앱은 복사할 수 없습니다."
                    } else {
                        "Choose a separate location. System apps cannot be copied."
                    }
                    .into());
                }
                if target.exists() {
                    // Returning to an earlier copy must never merge or overwrite its settings.
                    return self.finish_relocation();
                }
                let (src, id) = (e.dir.clone(), id.clone());
                self.locations.copying = Some(std::thread::spawn(move || {
                    apps::copy_install(&src, &target, &id)
                }));
                return Ok(());
            }
            if custom {
                next.insert(id.clone(), root.clone());
            } else {
                next.remove(id);
            }
        }
        self.commit_roots(next)?;
        let request = std::mem::take(&mut self.locations);
        self.rescan_locations();
        self.enqueue_installs(request.ids);
        Ok(())
    }

    fn finish_relocation(&mut self) -> Result<(), String> {
        let ko = self.is_ko();
        let (id, root) = self
            .locations
            .roots
            .iter()
            .next()
            .ok_or("Missing destination")?;
        let target = root.join(id);
        let default = root == &self.apps_dir;
        let meta = &self
            .entries
            .iter()
            .find(|e| e.meta.id == *id)
            .ok_or_else(|| id.clone())?
            .meta;
        if !apps::direct_install_dir(&target, id)
            || (!default && !apps::owned_install(&target, id))
            || apps::installed_executable(&target, meta).is_none()
        {
            return Err(if ko {
                "대상 폴더에 실행 가능한 설치본이 없습니다. 기존 위치를 유지합니다."
            } else {
                "No complete installation at the destination. The current location is unchanged."
            }
            .into());
        }
        let mut next = self.state.install_roots.clone();
        if default {
            next.remove(id);
        } else {
            next.insert(id.clone(), root.clone());
        }
        self.commit_roots(next)?;
        self.locations = Locations::default();
        self.rescan_locations();
        if !cfg!(test) {
            let _ = crate::assoc::register_all(&self.active_entries());
        }
        self.toast(
            if ko {
                "설치 위치 변경 완료 · 원본 유지"
            } else {
                "Location changed · Original retained"
            },
            OK,
        );
        Ok(())
    }

    fn commit_roots(&mut self, roots: HashMap<String, PathBuf>) -> Result<(), String> {
        let mut state = self.state.clone();
        state.install_roots = roots;
        self.commit_paths(state)
    }

    pub(in crate::ui) fn commit_paths(&mut self, state: State) -> Result<(), String> {
        state.try_save().map_err(|err| {
            if self.is_ko() {
                format!("경로 설정을 저장하지 못했습니다. {err}")
            } else {
                format!("Could not save folder settings. {err}")
            }
        })?;
        self.saved_state = state.clone();
        self.state = state;
        Ok(())
    }

    pub(super) fn rescan_locations(&mut self) {
        self.entries = apps::scan(
            &self.registry,
            &self.apps_dir,
            &self.exe_dir,
            &self.saves_dir,
            &self.state.install_roots,
        );
        self.refresh_status();
    }

    pub(super) fn install_locations(&mut self, ctx: &egui::Context) {
        if self.locations.ids.is_empty() {
            return;
        }
        let ko = self.is_ko();
        if self
            .locations
            .copying
            .as_ref()
            .is_some_and(|j| j.is_finished())
        {
            match self
                .locations
                .copying
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err(std::io::Error::other("copy failed")))
            {
                Ok(()) => {
                    self.locations.error = self.finish_relocation().err();
                    return;
                }
                Err(e) => self.locations.error = Some(e.to_string()),
            }
        }
        let mut confirm = false;
        let mut cancel = false;
        let copying = self.locations.copying.is_some();
        let change = self.locations.relocate;
        egui::Modal::new(Id::new("install_locations")).show(ctx, |ui| {
            ui.set_width((ctx.screen_rect().width() - 74.).clamp(270., 590.));
            ui.heading(if ko {
                "프로그램 설치 위치"
            } else {
                "Installation folders"
            });
            ui.label(match (change, ko) {
                (true, true) => {
                    "새 위치에는 복사합니다. 이전 설치본을 선택하면 덮어쓰지 않고 해당 위치로 전환합니다."
                }
                (true, false) => {
                    "Copy to a new location or switch to an existing installation without overwriting it."
                }
                (_, true) => "앱별 하위 폴더에 설치합니다. AI 모델은 별도로 선택해 받으세요.",
                (_, false) => "Each app gets a subfolder. AI models are installed separately.",
            });
            if self.locations.ids.iter().any(|id| id == crate::cardcraft::ID) {
                ui.label(if ko {
                    "CardCraft는 기본 브라우저에서 열립니다. 위치 변경 전 편집기의 파일 → 프로젝트 저장으로 작업을 보관하세요."
                } else {
                    "CardCraft opens in your browser. Use File → Save project before switching folders."
                });
            }
            if copying {
                ui.spinner();
                return;
            }
            if self.locations.roots.len() > 1
                && ui
                    .button(if ko {
                        "전체 위치 선택…"
                    } else {
                        "Choose for all…"
                    })
                    .clicked()
            {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    for path in self.locations.roots.values_mut() {
                        *path = dir.clone();
                    }
                }
            }
            ScrollArea::vertical()
                .max_height(ctx.screen_rect().height() * 0.48)
                .show(ui, |ui| {
                    for e in &self.entries {
                        let id = &e.meta.id;
                        let Some(root) = self.locations.roots.get_mut(id) else {
                            continue;
                        };
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.strong(e.meta.name());
                            if ui.button(if ko { "변경…" } else { "Browse…" }).clicked() {
                                if let Some(dir) =
                                    rfd::FileDialog::new().set_directory(&*root).pick_folder()
                                {
                                    *root = dir;
                                }
                            }
                            if ui.button(if ko { "기본값" } else { "Default" }).clicked()
                            {
                                *root = self.apps_dir.clone();
                            }
                        });
                        ui.label(
                            RichText::new(root.join(id).display().to_string())
                                .size(12.)
                                .color(MUTED),
                        );
                    }
                });
            if let Some(err) = &self.locations.error {
                ui.colored_label(ERR, err);
            }
            ui.horizontal(|ui| {
                cancel = ui.button(if ko { "취소" } else { "Cancel" }).clicked();
                confirm = primary_button(
                    ui,
                    match (change, ko) {
                        (true, true) => "위치 전환",
                        (true, false) => "Switch location",
                        (_, true) => "설치",
                        (_, false) => "Install",
                    },
                    BRAND,
                    vec2(134., 32.),
                )
                .clicked();
            });
        });
        if cancel {
            self.locations = Locations::default();
        }
        if confirm {
            self.locations.error = self.accept_locations().err();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_first_install_batch_per_app_and_copy_switch() {
        let dir = tempfile::tempdir().unwrap();
        let first = dir.path().join("portable");
        let second = dir.path().join("드라이브 2");
        let third = dir.path().join("external");
        for p in [&first, &second, &third] {
            std::fs::create_dir(p).unwrap();
        }
        let ctx = egui::Context::default();
        let mut app = Launcher::from_local(&ctx, first.clone(), vec![], State::default());
        assert!(!app.apps_dir.join("aicraft").exists());
        app.choose_locations(vec!["aicraft".into(), "cinemacraft".into()], false);
        app.locations
            .roots
            .insert("cinemacraft".into(), second.clone());
        app.accept_locations().unwrap();
        assert!(first.join("apps/aicraft/studio.json").is_file());
        assert!(second.join("cinemacraft/studio.json").is_file());
        app.choose_locations(vec!["aicraft".into()], true);
        app.locations
            .roots
            .insert("aicraft".into(), app.saves_dir.clone());
        assert!(app.accept_locations().is_err());
        app.locations.roots.insert("aicraft".into(), third.clone());
        app.accept_locations().unwrap();
        while !app.locations.copying.as_ref().unwrap().is_finished() {
            std::thread::sleep(Duration::from_millis(10));
        }
        app.install_locations(&ctx);
        assert!(app.locations.error.is_none());
        assert!(first.join("apps/aicraft/studio.json").is_file());
        let state = serde_json::from_str(&serde_json::to_string(&app.state).unwrap()).unwrap();
        let mut restored = Launcher::from_local(&ctx, first, vec![], state);
        let active = restored
            .entries
            .iter()
            .find(|e| e.meta.id == "aicraft")
            .unwrap();
        assert_eq!(active.dir, third.join("aicraft"));
        assert!(restored.installed(active));
        let original = restored.apps_dir.join("aicraft");
        std::fs::write(original.join("local-settings"), b"original").unwrap();
        std::fs::write(active.dir.join("local-settings"), b"copy").unwrap();
        restored.choose_locations(vec!["aicraft".into()], true);
        restored
            .locations
            .roots
            .insert("aicraft".into(), restored.apps_dir.clone());
        restored.accept_locations().unwrap();
        assert!(!restored.state.install_roots.contains_key("aicraft"));
        assert_eq!(
            restored
                .entries
                .iter()
                .find(|e| e.meta.id == "aicraft")
                .unwrap()
                .dir,
            original
        );
        restored.choose_locations(vec!["aicraft".into()], true);
        restored
            .locations
            .roots
            .insert("aicraft".into(), third.clone());
        restored.accept_locations().unwrap();
        assert_eq!(restored.state.install_roots["aicraft"], third);
        assert_eq!(
            std::fs::read(original.join("local-settings")).unwrap(),
            b"original"
        );
        assert_eq!(
            std::fs::read(third.join("aicraft/local-settings")).unwrap(),
            b"copy"
        );
        std::fs::rename(&third, dir.path().join("offline")).unwrap();
        restored.rescan_locations();
        let absent = restored
            .entries
            .iter()
            .find(|e| e.meta.id == "aicraft")
            .unwrap();
        assert!(!restored.installed(absent));
        assert!(!third.exists());
    }
}
