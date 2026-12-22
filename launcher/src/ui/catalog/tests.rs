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
