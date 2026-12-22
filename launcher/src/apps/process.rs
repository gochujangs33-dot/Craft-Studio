//! Process management: launching independent app instances and tracking their PIDs.

#[allow(unused_imports)]
use super::*;

use super::control::set_automation_roots;
use std::time::{Duration, Instant};

struct Instance {
    child: Child,
    started: Instant,
}

// TextureCraft 0.7.4 can crash in the Windows Vulkan driver during initialization.
// Keep an explicit user backend, and never change the parent environment.
#[cfg(any(windows, test))]
fn configure_graphics(cmd: &mut Command, id: &str, backend: Option<&std::ffi::OsStr>) {
    if id == "texturecraft" && backend.is_none_or(|v| v.is_empty()) {
        cmd.env("WGPU_BACKEND", "dx12");
    }
}

#[derive(Default)]
pub struct Runner {
    children: HashMap<String, Vec<Instance>>,
}

impl Runner {
    fn track(&mut self, id: &str, child: Child) -> u32 {
        let pid = child.id();
        self.children.entry(id.to_owned()).or_default().push(Instance { child, started: Instant::now() });
        pid
    }

    pub fn launch(
        &mut self,
        id: &str,
        exe: &Path,
        save_dir: &Path,
        file: Option<&Path>,
    ) -> std::io::Result<u32> {
        #[cfg(target_os = "macos")]
        if exe.extension().is_some_and(|e| e.eq_ignore_ascii_case("app")) {
            // Keep the child alive until this specific app instance exits. Without -W,
            // open exits immediately, leaving the launcher free to remove a running app.
            let mut cmd = Command::new("open");
            cmd.args(["-n", "-W"]).arg(exe);
            if save_dir.is_dir() {
                cmd.current_dir(save_dir);
            }
            let mut subargs = Vec::new();
            let control_port = instance_control_port(id);
            if let Some(port) = control_port {
                subargs.push("--control".to_string());
                subargs.push(port.to_string());
            }
            if let Some(f) = file {
                subargs.push(f.to_string_lossy().to_string());
            }
            if !subargs.is_empty() {
                cmd.arg("--args");
                for a in subargs {
                    cmd.arg(a);
                }
            }
            cmd.env("ARTCRAFT_PROJECTS_DIR", save_dir);
            cmd.env("ARTCRAFT_SAVES_DIR", save_dir);
            if let Some(port) = control_port {
                let port_str = port.to_string();
                let upper = id.to_uppercase();
                cmd.env(format!("{upper}_CONTROL_PORT"), &port_str);
                cmd.env(format!("{upper}_CONTROL_TOKEN"), control_token());
                cmd.env("ARTCRAFT_CONTROL_PORT", &port_str);
                cmd.env("ARTCRAFT_CONTROL_TOKEN", control_token());
                set_automation_roots(&mut cmd, id, save_dir);
            }
            return Ok(self.track(id, cmd.spawn()?));
        }

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Ok(meta) = exe.metadata() {
                let mut perms = meta.permissions();
                if perms.mode() & 0o111 == 0 {
                    perms.set_mode(perms.mode() | 0o755);
                    let _ = std::fs::set_permissions(exe, perms);
                }
            }
        }

        let mut cmd = Command::new(exe);
        #[cfg(windows)]
        configure_graphics(&mut cmd, id, std::env::var_os("WGPU_BACKEND").as_deref());

        // Sets current working directory to the user's SavedFiles/<AppName> folder
        // so open/save dialogs default directly to the exe's subfolder!
        if save_dir.is_dir() {
            cmd.current_dir(save_dir);
        } else if let Some(dir) = exe.parent() {
            cmd.current_dir(dir);
        }

        // Export environment variables pointing to the dedicated save folders
        cmd.env("ARTCRAFT_PROJECTS_DIR", save_dir);
        cmd.env("ARTCRAFT_SAVES_DIR", save_dir);

        // Control port, token, and environment variables for all Craft apps (including hop)
        if let Some(port) = instance_control_port(id) {
            // Pass `--control <port>` argument so the app starts its live RPC control server
            cmd.arg("--control");
            cmd.arg(port.to_string());

            let port_str = port.to_string();
            let upper = id.to_uppercase();

            // 1. App-specific control port and token (e.g. PHOTOCRAFT_CONTROL_PORT)
            cmd.env(format!("{upper}_CONTROL_PORT"), &port_str);
            cmd.env(format!("{upper}_CONTROL_TOKEN"), control_token());

            // 2. Generic ArtCraft suite control environment variables
            cmd.env("ARTCRAFT_CONTROL_PORT", &port_str);
            cmd.env("ARTCRAFT_CONTROL_TOKEN", control_token());

            // 3. Automation read & write sandbox: the SavedFiles folder only
            set_automation_roots(&mut cmd, id, save_dir);
        }

        if let Some(f) = file {
            cmd.arg(f);
        }
        cmd.stdin(std::process::Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
            cmd.creation_flags(CREATE_NEW_PROCESS_GROUP);
        }
        Ok(self.track(id, cmd.spawn()?))
    }

    /// Drops children that have exited and logs exit status.
    pub fn poll(&mut self) -> Vec<(String, std::process::ExitStatus)> {
        let mut failures = Vec::new();
        for (id, list) in &mut self.children {
            list.retain_mut(|instance| match instance.child.try_wait() {
                Ok(None) => true,
                Ok(Some(status)) => {
                    log(&format!("app {id} (pid {}) exited: {status}", instance.child.id()));
                    if !status.success() && instance.started.elapsed() < Duration::from_secs(30) {
                        failures.push((id.clone(), status));
                    }
                    false
                }
                Err(e) => {
                    log(&format!("app {id} (pid {}) wait error: {e}", instance.child.id()));
                    false
                }
            });
        }
        self.children.retain(|_, v| !v.is_empty());
        failures
    }

    pub fn is_running(&self, id: &str) -> bool {
        self.children.contains_key(id)
    }

    pub fn pids(&self, id: &str) -> Vec<u32> {
        self.children.get(id).map(|v| v.iter().map(|instance| instance.child.id()).collect()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graphics_override_is_scoped_and_respects_user_choice() {
        for (id, backend, expected) in [
            ("texturecraft", None, Some("dx12")),
            ("texturecraft", Some("vulkan"), None),
            ("materialcraft", None, None),
        ] {
            let mut cmd = Command::new("example");
            configure_graphics(&mut cmd, id, backend.map(std::ffi::OsStr::new));
            let value = cmd.get_envs().find(|(key, _)| *key == "WGPU_BACKEND")
                .and_then(|(_, value)| value).and_then(|value| value.to_str());
            assert_eq!(value, expected);
        }
    }

    #[test]
    fn early_failure_is_reported_once() {
        let mut runner = Runner::default();
        #[cfg(windows)]
        let child = Command::new("cmd.exe").args(["/D", "/C", "exit 7"]).spawn().unwrap();
        #[cfg(not(windows))]
        let child = Command::new("sh").args(["-c", "exit 7"]).spawn().unwrap();
        runner.track("texturecraft", child);
        runner.children.get_mut("texturecraft").unwrap()[0].child.wait().unwrap();
        let failures = runner.poll();
        assert_eq!(failures.len(), 1);
        assert_eq!(failures[0].1.code(), Some(7));
        assert!(!runner.is_running("texturecraft"));
        assert!(runner.poll().is_empty());
    }
}
