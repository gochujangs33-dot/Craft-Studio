//! Repository and suite update checks.

use super::{fetch_url_string, is_newer, UpdateManager, SUITE_REPO};
use std::{sync::Arc, thread};

/// Latest release tag of `owner/repo` without its `v`, if it looks like a version.
fn latest_release_version(repo_path: &str) -> Option<String> {
    let rel_json = fetch_url_string(&format!("https://api.github.com/repos/{repo_path}/releases/latest"))?;
    let rel = serde_json::from_str::<serde_json::Value>(&rel_json).ok()?;
    let ver = rel.get("tag_name")?.as_str()?.trim_start_matches('v').to_string();
    ver.chars().next().is_some_and(|c| c.is_ascii_digit()).then_some(ver)
}

impl UpdateManager {
    /// Checks the user's own GitHub (suite `version.json`, suite releases, linked repositories) for
    /// all apps in a background thread. With `include_upstream` it also asks each app's original
    /// repository for its latest release; only the update center asks for that.
    pub fn check_all_updates(&mut self, repos: Vec<(String, String, bool)>, include_upstream: bool) {
        if self.is_checking {
            return;
        }
        self.is_checking = true;
        let latest_store = Arc::clone(&self.latest_versions);
        let upstream_store = Arc::clone(&self.upstream_versions);
        let tx = self.sender.clone();

        thread::spawn(move || {
            let mut found = 0;
            let suite_repo = SUITE_REPO;
            let user_reg = crate::apps::get_user_registry_path();

            // Tier 0: Sync remote registry.json so new cards appear automatically (Immune to API rate limit)
            let reg_url = format!("https://raw.githubusercontent.com/{suite_repo}/main/registry.json");
            if let Some(reg_json) = fetch_url_string(&reg_url) {
                // Only replace the cached registry with a complete, schema-valid document so a
                // truncated download or an HTML error page can never corrupt the app list.
                if serde_json::from_str::<crate::apps::Registry>(&reg_json).is_ok_and(|r| !r.apps.is_empty()) {
                    if let Some(parent) = user_reg.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    let tmp = user_reg.with_extension("json.tmp");
                    if std::fs::write(&tmp, &reg_json).is_ok() && std::fs::rename(&tmp, &user_reg).is_err() {
                        let _ = std::fs::remove_file(&tmp);
                    }
                }
            }

            // Tier 1: Check remote version.json manifest (Single fast request, immune to API rate limits!)
            let ver_url = format!("https://raw.githubusercontent.com/{suite_repo}/main/version.json");
            if let Some(ver_json) = fetch_url_string(&ver_url) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&ver_json) {
                    if let Some(apps) = v.get("apps").and_then(|a| a.as_object()) {
                        if let Ok(mut map) = latest_store.lock() {
                            for (id, val) in apps {
                                if let Some(ver) = val.get("version").and_then(|v| v.as_str()) {
                                    let clean_ver = ver.trim_start_matches('v').to_string();
                                    if let Some(existing) = map.get(id) {
                                        if is_newer(&clean_ver, existing) {
                                            map.insert(id.clone(), clean_ver);
                                        }
                                    } else {
                                        map.insert(id.clone(), clean_ver);
                                    }
                                    found += 1;
                                }
                            }
                        }
                    }
                }
            }

            // Tier 2: Repositories the user linked in place of the official one count as their own
            // GitHub. An original (storytold) repository is asked only with `include_upstream`,
            // and its answer goes to the separate upstream list, never to the user's versions.
            for (id, repo_url, is_custom) in &repos {
                let repo_path = repo_url
                    .trim_start_matches("https://github.com/")
                    .trim_start_matches("http://github.com/")
                    .trim_matches('/');
                if repo_path.is_empty() || repo_path.eq_ignore_ascii_case(suite_repo) {
                    continue;
                }
                if !is_custom && !include_upstream {
                    continue;
                }
                let Some(clean_ver) = latest_release_version(repo_path) else { continue };
                if *is_custom {
                    if let Ok(mut map) = latest_store.lock() {
                        map.insert(id.clone(), clean_ver);
                    }
                } else if let Ok(mut map) = upstream_store.lock() {
                    map.insert(id.clone(), clean_ver);
                }
                found += 1;
            }

            // Tier 3: Check GitHub Releases latest assets if version.json yielded few results
            if found < 5 {
                let rel_url = format!("https://api.github.com/repos/{suite_repo}/releases/latest");
                if let Some(rel_json) = fetch_url_string(&rel_url) {
                    if let Ok(rel) = serde_json::from_str::<serde_json::Value>(&rel_json) {
                        if let Some(assets) = rel.get("assets").and_then(|a| a.as_array()) {
                            if let Ok(mut map) = latest_store.lock() {
                                for a in assets {
                                    if let Some(name) = a.get("name").and_then(|n| n.as_str()) {
                                        let lower = name.to_lowercase();
                                        let parts: Vec<&str> = lower.split('-').collect();
                                        if parts.len() >= 2 {
                                            let id = parts[0].to_string();
                                            let ver = parts[1].trim_start_matches('v').to_string();
                                            if ver.chars().next().map_or(false, |c| c.is_ascii_digit()) {
                                                if let Some(existing) = map.get(&id) {
                                                    if is_newer(&ver, existing) {
                                                        map.insert(id, ver);
                                                    }
                                                } else {
                                                    map.insert(id, ver);
                                                }
                                                found += 1;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            let success = found > 0;
            let _ = tx.send(("__check_all__".to_string(), success, format!("{found}개 프로그램 최신 정보 매칭 완료")));
        });
    }
}
