//! Read bundled and installed versions without making network requests.

use super::{is_newer, UpdateManager};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

impl UpdateManager {
    pub(super) fn read_local_manifest(exe_dir: &Path) -> HashMap<String, String> {
        let mut map = HashMap::new();
        #[allow(unused_mut)]
        let mut candidates = vec![
            exe_dir.join("version.json"),
            exe_dir.join("../version.json"),
            exe_dir.join("../Resources/version.json"),
            exe_dir.join("../../Resources/version.json"),
            PathBuf::from("version.json"),
        ];
        #[cfg(target_os = "macos")]
        if let Some(home) = std::env::var_os("HOME") {
            candidates.push(PathBuf::from(home).join("Library/Application Support/ArtCraftStudio/version.json"));
        }
        for path in &candidates {
            if path.exists() {
                if let Ok(content) = std::fs::read_to_string(path) {
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&content) {
                        if let Some(apps) = v.get("apps").and_then(|a| a.as_object()) {
                            for (id, app_info) in apps {
                                if let Some(ver) = app_info.get("version").and_then(|s| s.as_str()) {
                                    map.insert(id.clone(), ver.trim_start_matches('v').to_string());
                                }
                            }
                            if !map.is_empty() {
                                break;
                            }
                        }
                    }
                }
            }
        }

        if map.is_empty() {
            let manifest: serde_json::Value = serde_json::from_str(include_str!("../../../version.json")).unwrap();
            if let Some(apps) = manifest["apps"].as_object() {
                for (id, app) in apps {
                    if let Some(version) = app["version"].as_str() {
                        map.insert(id.clone(), version.to_owned());
                    }
                }
            }
        }

        // Also check actual installed .version files inside apps/, Resources/apps/, and user Application Support
        #[allow(unused_mut)]
        let mut app_roots = vec![
            exe_dir.join("apps"),
            exe_dir.join("dist/apps"),
            PathBuf::from("dist/apps"),
            exe_dir.join("../Resources/apps"),
            exe_dir.join("../../Resources/apps"),
        ];
        #[cfg(target_os = "macos")]
        if let Some(home) = std::env::var_os("HOME") {
            app_roots.push(PathBuf::from(home).join("Library/Application Support/ArtCraftStudio/apps"));
        }
        for root in &app_roots {
            if let Ok(rd) = std::fs::read_dir(root) {
                for ent in rd.flatten() {
                    let ver_file = ent.path().join(".version");
                    if let Ok(content) = std::fs::read_to_string(ver_file) {
                        let v = content.trim().trim_start_matches('v').to_string();
                        let id = ent.file_name().to_string_lossy().to_string();
                        if let Some(existing) = map.get(&id) {
                            if is_newer(&v, existing) {
                                map.insert(id, v);
                            }
                        } else {
                            map.insert(id, v);
                        }
                    }
                }
            }
        }

        map
    }
}
