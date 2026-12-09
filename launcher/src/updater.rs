//! In-place replacement updater module (3M-style in-place app replacement)

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Creates a completely silent background process with no console window popping up
fn silent_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// Fetches response body from a URL using curl, automatically stripping UTF-8 BOM
pub(crate) fn fetch_url_string(url: &str) -> Option<String> {
    let prog = if cfg!(windows) { "curl.exe" } else { "curl" };
    let output = silent_command(prog)
        // TLS certificates are verified (no `-k`): the registry/version data fetched here decides
        // which binaries the updater downloads and runs. curl.exe on Windows uses the system
        // certificate store, so corporate SSL-inspection roots installed there still work.
        .args(["-L", "-s", "--fail", "--max-time", "6", "-A", "ArtCraftStudio", url])
        .output()
        .ok()?;
    if output.status.success() {
        let text = String::from_utf8_lossy(&output.stdout).to_string();
        let cleaned = text.trim_start_matches('\u{feff}').trim().to_string();
        if !cleaned.is_empty() {
            return Some(cleaned);
        }
    }
    None
}

pub const UPDATE_SCRIPT_PS1: &str = include_str!("../../scripts/update-app.ps1");
#[allow(dead_code)]
pub const UPDATE_SCRIPT_SH: &str = include_str!("../../scripts/update-app.sh");

/// The suite repository: its `version.json` lists the versions the user has published ("my GitHub").
pub const SUITE_REPO: &str = "gochujangs33-dot/Craft-Studio";

/// Where an update comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateSource {
    /// The user's own GitHub: the suite's `version.json`, or a repository the user linked.
    Mine,
    /// The app's original repository (storytold/*), newer than anything the user published.
    Upstream,
}

/// Which update, if any, an installed app has. The user's own release always wins: an upstream
/// release only counts when it is newer than both the installed and the user's version.
pub fn pending_update(installed: Option<&str>, mine: Option<&str>, upstream: Option<&str>) -> Option<(UpdateSource, String)> {
    let installed = installed?;
    if let Some(m) = mine.filter(|m| is_newer(m, installed)) {
        return Some((UpdateSource::Mine, m.to_string()));
    }
    let up = upstream.filter(|u| is_newer(u, installed) && mine.is_none_or(|m| is_newer(u, m)))?;
    Some((UpdateSource::Upstream, up.to_string()))
}

pub struct UpdateManager {
    _exe_dir: PathBuf,
    sender: Sender<(String, bool, String)>,
    receiver: Receiver<(String, bool, String)>,
    in_progress: Arc<Mutex<HashSet<String>>>,
    /// Versions from the user's own GitHub (suite `version.json`, suite releases, linked repos).
    latest_versions: Arc<Mutex<HashMap<String, String>>>,
    /// Latest releases of the original repositories, filled only by a check from the update center.
    upstream_versions: Arc<Mutex<HashMap<String, String>>>,
    custom_sources: Arc<Mutex<HashMap<String, String>>>,
    progress: Arc<Mutex<HashMap<String, (f32, String)>>>,
    last_results: Arc<Mutex<HashMap<String, (bool, String)>>>,
    total_targets: Arc<Mutex<usize>>,
    completed_count: Arc<Mutex<usize>>,
    pub is_checking: bool,
}

/// Latest release tag of `owner/repo` without its `v`, if it looks like a version.
fn latest_release_version(repo_path: &str) -> Option<String> {
    let rel_json = fetch_url_string(&format!("https://api.github.com/repos/{repo_path}/releases/latest"))?;
    let rel = serde_json::from_str::<serde_json::Value>(&rel_json).ok()?;
    let ver = rel.get("tag_name")?.as_str()?.trim_start_matches('v').to_string();
    ver.chars().next().is_some_and(|c| c.is_ascii_digit()).then_some(ver)
}

/// Compares two version strings: returns true if `remote` is strictly newer than `local`
pub fn is_newer(remote: &str, local: &str) -> bool {
    let parse = |s: &str| -> Vec<u32> {
        s.trim_start_matches('v')
            .split('.')
            .filter_map(|p| p.parse::<u32>().ok())
            .collect()
    };
    let r = parse(remote);
    let l = parse(local);
    for (rv, lv) in r.iter().zip(l.iter()) {
        if rv > lv {
            return true;
        } else if rv < lv {
            return false;
        }
    }
    r.len() > l.len()
}

impl UpdateManager {
    pub fn new(exe_dir: PathBuf) -> Self {
        let (sender, receiver) = channel();
        let initial_versions = Self::read_local_manifest(&exe_dir);
        Self {
            _exe_dir: exe_dir,
            sender,
            receiver,
            in_progress: Arc::new(Mutex::new(HashSet::new())),
            latest_versions: Arc::new(Mutex::new(initial_versions)),
            upstream_versions: Arc::new(Mutex::new(HashMap::new())),
            custom_sources: Arc::new(Mutex::new(HashMap::new())),
            progress: Arc::new(Mutex::new(HashMap::new())),
            last_results: Arc::new(Mutex::new(HashMap::new())),
            total_targets: Arc::new(Mutex::new(1)),
            completed_count: Arc::new(Mutex::new(0)),
            is_checking: false,
        }
    }

    pub fn start_batch(&self, count: usize) {
        if let Ok(mut t) = self.total_targets.lock() {
            *t = count.max(1);
        }
        if let Ok(mut c) = self.completed_count.lock() {
            *c = 0;
        }
        if let Ok(mut m) = self.last_results.lock() {
            m.clear();
        }
    }


    #[allow(dead_code)]
    pub fn last_result(&self, app_id: &str) -> Option<(bool, String)> {
        self.last_results.lock().ok().and_then(|m| m.get(app_id).cloned())
    }

    pub fn overall_result(&self) -> Option<(bool, String)> {
        if let Ok(m) = self.last_results.lock() {
            if m.is_empty() {
                return None;
            }
            if let Some((_, (false, err_msg))) = m.iter().find(|(_, (succ, _))| !*succ) {
                return Some((false, err_msg.clone()));
            }
            if let Some((_, (true, msg))) = m.iter().next() {
                return Some((true, msg.clone()));
            }
        }
        None
    }

    pub fn clear_results(&self) {
        if let Ok(mut m) = self.last_results.lock() {
            m.clear();
        }
        if let Ok(mut c) = self.completed_count.lock() {
            *c = 0;
        }
    }

    pub fn get_progress(&self, app_id: &str) -> Option<(f32, String)> {
        self.progress.lock().ok().and_then(|m| m.get(app_id).cloned())
    }

    pub fn overall_progress(&self) -> Option<(f32, String)> {
        let total = self.total_targets.lock().ok().map(|t| *t).unwrap_or(1).max(1);
        let completed = self.completed_count.lock().ok().map(|c| *c).unwrap_or(0);

        if let Ok(m) = self.progress.lock() {
            if m.is_empty() {
                if completed >= total {
                    return Some((1.0, "업데이트 완료".to_string()));
                }
                return None;
            }
            let active_sum: f32 = m.values().map(|(p, _)| *p).sum();
            let effective = ((completed as f32 + active_sum) / total as f32).clamp(0.01, 1.0);
            let first_desc = m.values().next().map(|(_, d)| d.clone()).unwrap_or_else(|| "업데이트 처리 중...".to_string());
            let desc = if total > 1 {
                let cur_idx = (completed + 1).min(total);
                format!("[{cur_idx}/{total}] {first_desc}")
            } else {
                first_desc
            };
            Some((effective, desc))
        } else {
            None
        }
    }

    fn read_local_manifest(exe_dir: &Path) -> HashMap<String, String> {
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

    pub fn is_updating(&self, app_id: &str) -> bool {
        self.in_progress.lock().map(|set| set.contains(app_id)).unwrap_or(false)
    }

    pub fn has_active_updates(&self) -> bool {
        self.in_progress.lock().map(|set| !set.is_empty()).unwrap_or(false)
    }

    pub fn latest_version(&self, app_id: &str) -> Option<String> {
        self.latest_versions.lock().ok().and_then(|map| map.get(app_id).cloned())
    }

    /// Latest release of the app's original repository, once the update center has checked it.
    pub fn upstream_version(&self, app_id: &str) -> Option<String> {
        self.upstream_versions.lock().ok().and_then(|map| map.get(app_id).cloned())
    }

    /// The update the app has, if any: see [`pending_update`].
    pub fn pending_update(&self, app_id: &str, installed: Option<&str>) -> Option<(UpdateSource, String)> {
        pending_update(installed, self.latest_version(app_id).as_deref(), self.upstream_version(app_id).as_deref())
    }

    pub fn mark_updated(&self, app_id: &str, current_ver: &str) {
        if let Ok(mut map) = self.latest_versions.lock() {
            map.insert(app_id.to_string(), current_ver.to_string());
        }
    }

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
        let custom_sources = Arc::clone(&self.custom_sources);
        let tx = self.sender.clone();
        let exe_dir = self._exe_dir.clone();

        thread::spawn(move || {
            let mut found = 0;
            let suite_repo = SUITE_REPO;
            let user_reg = crate::apps::get_user_registry_path(&exe_dir);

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
                    if let Ok(mut sources) = custom_sources.lock() {
                        sources.insert(id.clone(), repo_path.to_string());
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

    /// Triggers an in-place replacement update for a specific app. `Mine` installs the version
    /// the user published (suite `version.json`, then the linked or official repository);
    /// `Upstream` installs the original repository's latest release and skips the suite.
    pub fn update_app(&self, app_id: &str, repo_url: &str, dest_dir: &Path, source: UpdateSource) -> bool {
        if self.is_updating(app_id) {
            return false;
        }

        // Add to in-progress set
        if let Ok(mut set) = self.in_progress.lock() {
            set.insert(app_id.to_string());
        }

        let app_id = app_id.to_string();
        let repo_url = repo_url.to_string();
        let dest_dir = dest_dir.to_path_buf();
        let in_progress = Arc::clone(&self.in_progress);
        let progress_store = Arc::clone(&self.progress);
        let latest_store = Arc::clone(&self.latest_versions);
        let last_results = Arc::clone(&self.last_results);
        let completed_count = Arc::clone(&self.completed_count);
        let tx = self.sender.clone();

        // Clear previous result for this app
        if let Ok(mut map) = last_results.lock() {
            map.remove(&app_id);
        }

        // Initialize progress
        if let Ok(mut map) = progress_store.lock() {
            map.insert(app_id.clone(), (0.05, "업데이트 준비 중...".to_string()));
        }

        // Ensure update script exists on disk
        // Windows PowerShell 5.1 reads a BOM-less .ps1 in the ANSI code page (CP949 on Korean
        // Windows), which garbles the script's Korean string literals, so prefix a UTF-8 BOM.
        // One file per app keeps parallel "update all" runs from rewriting a script in use.
        #[cfg(windows)]
        let script_path = std::env::temp_dir().join(format!("artcraft_update_app_{app_id}.ps1"));
        #[cfg(windows)]
        let _ = std::fs::write(
            &script_path,
            format!("\u{feff}{}", UPDATE_SCRIPT_PS1.trim_start_matches('\u{feff}')),
        );

        #[cfg(not(windows))]
        let script_path = std::env::temp_dir().join("artcraft_update_app.sh");
        #[cfg(not(windows))]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::write(&script_path, UPDATE_SCRIPT_SH);
            let _ = std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o755));
        }

        let source_arg = match source {
            UpdateSource::Mine => "suite",
            UpdateSource::Upstream => "upstream",
        };
        #[allow(unused_variables)]
        let target_ver = match source {
            UpdateSource::Mine => self.latest_version(&app_id),
            UpdateSource::Upstream => self.upstream_version(&app_id),
        }
        .unwrap_or_default();

        thread::spawn(move || {
            let script_str = script_path.display().to_string();
            let dest_str = dest_dir.display().to_string();

            #[cfg(windows)]
            let child = silent_command("powershell")
                .args([
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                    &script_str,
                    "-AppId",
                    &app_id,
                    "-RepoUrl",
                    &repo_url,
                    "-DestDir",
                    &dest_str,
                    "-Source",
                    source_arg,
                ])
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn();

            #[cfg(not(windows))]
            let child = silent_command("sh")
                .args([
                    &script_str,
                    &app_id,
                    &repo_url,
                    &dest_str,
                    SUITE_REPO,
                    &target_ver,
                    source_arg,
                ])
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn();

            let mut last_status = None;
            let mut err_out = String::new();
            if let Ok(mut proc) = child {
                let stderr_handle = proc.stderr.take();
                let stderr_thread = std::thread::spawn(move || {
                    let mut s = String::new();
                    if let Some(mut err_pipe) = stderr_handle {
                        use std::io::Read;
                        let _ = err_pipe.read_to_string(&mut s);
                    }
                    s
                });

                if let Some(stdout) = proc.stdout.take() {
                    use std::io::{BufRead, BufReader};
                    let mut reader = BufReader::new(stdout);
                    let mut buf = Vec::new();
                    // Decode lossily: a line in an unexpected encoding must not drop progress updates.
                    while reader.read_until(b'\n', &mut buf).map(|n| n > 0).unwrap_or(false) {
                        let line = String::from_utf8_lossy(&buf).trim_end().to_string();
                        buf.clear();
                        if let Some(rest) = line.strip_prefix("PROGRESS:") {
                            if let Some((p_str, desc)) = rest.split_once(':') {
                                if let Ok(p_val) = p_str.parse::<f32>() {
                                    let norm = (p_val / 100.0).clamp(0.0, 1.0);
                                    if let Ok(mut map) = progress_store.lock() {
                                        map.insert(app_id.clone(), (norm, desc.trim().to_string()));
                                    }
                                }
                            }
                        }
                    }
                }
                last_status = proc.wait().ok();
                err_out = stderr_thread.join().unwrap_or_default();
            }

            let (success, msg) = match last_status {
                Some(s) if s.success() => {
                    let mut ver_str = String::new();
                    let ver_file = dest_dir.join(".version");
                    if let Ok(v) = std::fs::read_to_string(&ver_file) {
                        ver_str = v.trim().to_string();
                    }
                    // On macOS, if dest_dir is read-only, update script writes to ~/Library/Application Support/
                    #[cfg(target_os = "macos")]
                    if ver_str.is_empty() {
                        if let Some(home) = std::env::var_os("HOME") {
                            let u_ver = std::path::PathBuf::from(home)
                                .join("Library/Application Support/ArtCraftStudio/apps")
                                .join(&app_id)
                                .join(".version");
                            if let Ok(v) = std::fs::read_to_string(&u_ver) {
                                ver_str = v.trim().to_string();
                            }
                        }
                    }
                    if ver_str.is_empty() {
                        if let Ok(map) = latest_store.lock() {
                            if let Some(l) = map.get(&app_id) {
                                ver_str = l.clone();
                                let _ = std::fs::write(&ver_file, &ver_str);
                            }
                        }
                    } else if let Ok(mut map) = latest_store.lock() {
                        map.insert(app_id.clone(), ver_str.clone());
                    }
                    (true, format!("{app_id} 최신 버전(v{ver_str}) 업데이트 완료"))
                }
                Some(s) => {
                    let err_detail = if !err_out.trim().is_empty() {
                        format!(": {}", err_out.trim())
                    } else {
                        String::new()
                    };
                    (false, format!("{app_id} 업데이트 실패 (코드: {:?}{err_detail})", s.code()))
                }
                None => (false, format!("{app_id} 업데이트 프로세스 실행 실패")),
            };

            // Count failures too, so batch progress reflects processed apps and can reach 100%.
            if let Ok(mut c) = completed_count.lock() {
                *c += 1;
            }

            if let Ok(mut set) = in_progress.lock() {
                set.remove(&app_id);
            }
            if let Ok(mut map) = progress_store.lock() {
                map.remove(&app_id);
            }
            if let Ok(mut map) = last_results.lock() {
                map.insert(app_id.clone(), (success, msg.clone()));
            }

            let _ = tx.send((app_id, success, msg));
        });

        true
    }

    /// Polls completed update events: returns vec of (app_id, success, message)
    pub fn poll_events(&mut self) -> Vec<(String, bool, String)> {
        let mut events = Vec::new();
        while let Ok(ev) = self.receiver.try_recv() {
            if ev.0 == "__check_all__" {
                self.is_checking = false;
            }
            events.push(ev);
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use super::{is_newer, pending_update, UpdateSource};

    #[test]
    fn my_github_update_wins_over_upstream() {
        let mine = Some((UpdateSource::Mine, "0.24.0".to_string()));
        assert_eq!(pending_update(Some("0.23.1"), Some("0.24.0"), Some("0.24.4")), mine);
        assert_eq!(pending_update(Some("0.23.1"), Some("0.24.0"), None), mine);
    }

    #[test]
    fn upstream_update_only_when_newer_than_installed_and_mine() {
        let up = Some((UpdateSource::Upstream, "0.24.4".to_string()));
        // Nothing new on my GitHub, the original repository is ahead.
        assert_eq!(pending_update(Some("0.23.1"), Some("0.23.1"), Some("0.24.4")), up);
        // No entry in my version.json at all.
        assert_eq!(pending_update(Some("0.23.1"), None, Some("0.24.4")), up);
        // Already on the upstream version, or ahead of it.
        assert_eq!(pending_update(Some("0.24.4"), Some("0.23.1"), Some("0.24.4")), None);
        assert_eq!(pending_update(Some("0.25.0"), None, Some("0.24.4")), None);
    }

    #[test]
    fn no_update_without_install_or_newer_version() {
        assert_eq!(pending_update(None, Some("1.0.0"), Some("2.0.0")), None);
        assert_eq!(pending_update(Some("1.0.0"), Some("1.0.0"), Some("1.0.0")), None);
        assert_eq!(pending_update(Some("1.0.0"), None, None), None);
    }

    #[test]
    fn upstream_source_skips_suite_in_update_scripts() {
        let ps1 = super::UPDATE_SCRIPT_PS1;
        assert!(ps1.contains(r#"[ValidateSet("suite", "upstream")]"#));
        assert!(ps1.contains("if (-not $downloadUrl -and $useSuite) {"), "Tier 0 must skip version.json");
        assert!(ps1.contains("if (-not $downloadUrl -and $SuiteRepo -and $useSuite) {"), "suite releases must be skipped");
        let sh = super::UPDATE_SCRIPT_SH;
        assert!(sh.contains(r#"SOURCE="${6:-suite}""#));
        assert!(sh.contains(r#"if [ "$SOURCE" = "upstream" ]; then"#));
    }

    #[test]
    fn version_comparison() {
        assert!(is_newer("0.25.1", "0.25.0"));
        assert!(is_newer("v1.10.0", "1.9.9"));
        assert!(is_newer("1.0.1", "1.0"));
        assert!(!is_newer("1.0.0", "1.0.0"));
        assert!(!is_newer("0.9.9", "v1.0.0"));
        assert!(!is_newer("1.0", "1.0.1"));
    }

    #[test]
    fn embedded_update_script_has_no_tls_bypass() {
        let script = super::UPDATE_SCRIPT_PS1;
        assert!(!script.contains("curl.exe -k"));
        assert!(!script.contains("ServerCertificateValidationCallback = { $true }"));
        assert!(!script.contains("PROGRESS:$pct:"), "colon after $pct is parsed as a drive-qualified variable");
    }
}
