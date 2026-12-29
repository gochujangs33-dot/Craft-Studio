//! Run the per-app installer and collect process output and progress.

use super::{scripts, silent_command, UpdateManager, UpdateSource};
#[cfg(not(windows))]
use super::SUITE_REPO;
use std::{path::Path, sync::Arc, thread};

impl UpdateManager {
    /// Triggers an in-place replacement update for a specific app. `Mine` installs the version
    /// the user published (suite `version.json`, then the linked or official repository);
    /// `Upstream` installs the original repository's latest release and skips the suite.
    pub fn update_app(&mut self, app_id: &str, repo_url: &str, dest_dir: &Path, source: UpdateSource) -> bool {
        if !self.has_active_updates() {
            self.clear_results();
        }
        if !self.in_progress.insert(app_id.to_string()) {
            return false;
        }

        let app_id = app_id.to_string();
        let repo_url = repo_url.to_string();
        let dest_dir = dest_dir.to_path_buf();
        let progress_store = Arc::clone(&self.progress);
        let latest_store = Arc::clone(&self.latest_versions);
        let tx = self.sender.clone();

        // Clear previous result for this app
        self.last_results.remove(&app_id);

        // Initialize progress
        if let Ok(mut map) = progress_store.lock() {
            map.insert(app_id.clone(), (0.05, "업데이트 준비 중...".to_string()));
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
            if app_id == crate::cardcraft::ID {
                let result = crate::cardcraft::download(&dest_dir, |fraction| {
                    if let Ok(mut map) = progress_store.lock() {
                        map.insert(app_id.clone(), (fraction, "CardCraft".into()));
                    }
                });
                if let Ok(mut map) = progress_store.lock() { map.remove(&app_id); }
                let (ok, msg) = match result {
                    Ok(()) => (true, "CardCraft 설치 완료 · Installed".to_owned()),
                    Err(e) => (false, format!("CardCraft · {e}")),
                };
                let _ = tx.send((app_id, ok, msg));
                return;
            }
            let installer = match scripts::Installer::prepare() {
                Ok(installer) => installer,
                Err(err) => {
                    if let Ok(mut map) = progress_store.lock() {
                        map.remove(&app_id);
                    }
                    let _ = tx.send((app_id, false, err.to_string()));
                    return;
                }
            };
            let script_str = installer.path.display().to_string();
            let dest_str = dest_dir.display().to_string();
            // Keep large archives and backups on the selected volume.
            let scratch = match tempfile::Builder::new().prefix(".artcraft-job-")
                .tempdir_in(dest_dir.parent().unwrap_or(&dest_dir)) {
                Ok(dir) => dir,
                Err(err) => { let _ = tx.send((app_id, false, err.to_string())); return; }
            };

            #[cfg(windows)]
            let child = silent_command("powershell")
                .env("TEMP", scratch.path()).env("TMP", scratch.path())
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
                .env("TMPDIR", scratch.path())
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

            if let Ok(mut map) = progress_store.lock() {
                map.remove(&app_id);
            }

            let _ = tx.send((app_id, success, msg));
        });

        true
    }
}
