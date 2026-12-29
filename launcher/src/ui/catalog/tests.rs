use super::*;

fn fixture() -> (tempfile::TempDir, Launcher) {
    let base = tempfile::tempdir().unwrap();
    let dir = base.path().join("portable");
    std::fs::create_dir_all(&dir).unwrap();
    let mut registry: serde_json::Value = serde_json::from_str(include_str!("../../../../registry.json")).unwrap();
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
    let total = if cfg!(windows) { 24 } else { 23 };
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
    app.entries = apps::scan(&app.registry, &app.apps_dir, &app.exe_dir, &app.saves_dir, &app.state.install_roots);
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
fn card_sizes_distinguish_estimates_actual_sizes_and_shortcuts() {
    let (_root, mut app) = fixture();
    app.state.language = "ko".into();
    for e in &app.entries {
        if e.meta.web_app {
            assert_eq!(app.card_size_label(e), "웹 앱 · 설치 불필요");
        } else {
            assert!(e.meta.install_bytes.get("windows").is_some_and(|&n| n > 0));
        }
    }
    let os = std::env::consts::OS.to_string();
    app.entries[0].meta.install_bytes.insert(os, 1_250_000_000);
    assert_eq!(app.card_size_label(&app.entries[0]), "설치 예상  1.25 GB");
    app.state.custom_repos.insert(app.entries[0].meta.id.clone(), "fork".into());
    assert_eq!(app.card_size_label(&app.entries[0]), "용량 미확인");
    app.entries[0].exe = Some("installed".into());
    app.entries[0].size_bytes = 88_000_000;
    assert_eq!(app.card_size_label(&app.entries[0]), "설치 용량  88 MB");
    app.state.language = "en".into();
    assert_eq!(app.card_size_label(&app.entries[0]), "Installed  88 MB");
}

#[test]
fn both_card_views_paint_the_size_in_each_language() {
    let (_root, mut app) = fixture();
    let ctx = egui::Context::default();
    apply(&ctx);
    app.icons.clear();
    app.entries[0].meta.install_bytes.insert(std::env::consts::OS.into(), 154_000_000);
    for lang in ["ko", "en"] {
        app.state.language = lang.into();
        for installed in [false, true] {
            app.entries[0].exe = installed.then(|| "installed".into());
            app.entries[0].size_bytes = if installed { 3_250_000_000 } else { 0 };
            let expected = app.card_size_label(&app.entries[0]);
            let mut actions = Vec::new();
            let frame = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    if installed {
                        app.card(ui, 0, vec2(236.0, 220.0), &mut actions);
                    } else {
                        ui.set_width(440.0);
                        app.catalog_view(ui, &mut actions);
                    }
                });
            });
            assert!(frame.shapes.iter().any(|s| {
                matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == expected && !t.galley.elided)
            }), "missing card label: {expected}");
        }
    }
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
            for tab in [Tab::Available, Tab::Licenses, Tab::Launcher, Tab::Models] {
                let raw = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 650.0))),
                    ..Default::default()
                };
                let mut actions = Vec::new();
                let frame = ctx.run(raw, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| match tab {
                        Tab::Available => app.catalog_view(ui, &mut actions),
                        Tab::Models => app.model_page(ui),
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

#[test]
fn native_editions_install_offline_and_uninstall_separately() {
    let home = tempfile::tempdir().unwrap();
    let mut app = Launcher::from_local(&egui::Context::default(),home.path().to_owned(),vec![],State::default());
    let drive = home.path().join("external 한글");
    std::fs::create_dir(&drive).unwrap();
    app.state.install_roots.insert("cinemacraft".into(),drive.clone());
    app.entries = apps::scan(&app.registry,&app.apps_dir,&app.exe_dir,&app.saves_dir,&app.state.install_roots);
    app.enqueue_installs(vec!["aicraft".into(),"cinemacraft".into()]);
    assert_eq!(app.installed_count(),2);
    assert!(!app.updater.has_active_updates());
    assert!(drive.join("cinemacraft/studio.json").is_file());
    assert!(!app.apps_dir.join("cinemacraft").exists());
    assert!(app.update_repos().is_empty());
    let projects=app.saves_dir.join("CinemaCraft");
    std::fs::write(projects.join("project"),"retain").unwrap();
    let model_root=drive.join("ArtCraftAI");
    std::fs::create_dir(&model_root).unwrap();
    std::fs::write(model_root.join("model"),"retain").unwrap();
    app.perform_uninstall("cinemacraft");
    assert!(!drive.join("cinemacraft").exists());
    assert!(projects.join("project").exists());
    assert!(model_root.join("model").exists());
    assert_eq!(app.installed_count(),1);
}

#[test]
fn cardcraft_can_be_installed_in_a_selected_folder_with_a_legacy_registry() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path().join("portable");
    std::fs::create_dir(&base).unwrap();
    let mut registry: serde_json::Value =
        serde_json::from_str(include_str!("../../../../registry.json")).unwrap();
    registry["apps"].as_array_mut().unwrap().retain(|a| a["id"] != "cardcraft");
    std::fs::write(base.join("registry.json"), registry.to_string()).unwrap();
    let drive = temp.path().join("다른 저장소");
    std::fs::create_dir(&drive).unwrap();
    let mut state=State::default();
    state.install_roots.insert("cardcraft".into(),drive.clone());
    let mut app=Launcher::from_local(&egui::Context::default(),base,vec![],state);
    let i=app.entries.iter().position(|e|e.meta.id=="cardcraft").unwrap();
    assert_eq!(app.entries[i].meta.name(),"CardCraft");
    assert_eq!(app.entries[i].meta.license_label(),"Apache-2.0");
    assert!(app.catalog_choices().2.contains(&"cardcraft".to_owned()));
    let dest=drive.join("cardcraft");
    assert_eq!(app.entries[i].dir,dest);
    let html=Path::new(env!("CARGO_MANIFEST_DIR")).join("../CardCraft/out/CardCraft.html");
    if !html.exists() && std::env::var_os("CARDCRAFT_TEST_PACKAGE").is_none(){return;}
    apps::prepare_install(&dest,"cardcraft",true).unwrap();
    std::fs::copy(html,dest.join("CardCraft.html")).unwrap();
    app.rescan_locations();
    let entry=&app.entries[i];
    assert!(app.installed(entry));
    assert!(!app.can_update(entry));
    assert!(!app.active_entries().iter().any(|a|a.meta.id=="cardcraft"));
    assert_eq!(entry.version.as_deref(),Some("1.0.0"));
    let document=dest.join("소중한 작업.cardcraft");
    std::fs::write(&document,"preserve").unwrap();
    app.perform_uninstall("cardcraft");
    assert!(!app.installed(&app.entries[i]));
    assert!(!dest.join("CardCraft.html").exists());
    assert_eq!(std::fs::read(document).unwrap(),b"preserve");
}
