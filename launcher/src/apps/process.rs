//! Process management: launching independent app instances and tracking their PIDs.

#[allow(unused_imports)]
use super::*;

pub const COMMON_CONTROL_TOKEN: &str =
    "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// Returns the assigned control port for Craft applications.
/// PhotoCraft is 49152, VectorCraft is 49153, FilmCraft is 49154, ... HopCraft is 49165.
pub fn get_app_control_port(id: &str) -> Option<u16> {
    match id.to_ascii_lowercase().as_str() {
        "photocraft" => Some(49152),
        "vectorcraft" => Some(49153),
        "filmcraft" => Some(49154),
        "lightcraft" => Some(49155),
        "pdfcraft" => Some(49156),
        "effectcraft" => Some(49157),
        "designcraft" => Some(49158),
        "wordcraft" => Some(49159),
        "deckcraft" => Some(49160),
        "gridcraft" => Some(49161),
        "cadcraft" => Some(49162),
        "solidcraft" => Some(49166),
        "soundcraft" => Some(49163),
        "figcraft" => Some(49164),
        "hop" => Some(49165),
        "cutcraft" => Some(49167),
        "texturecraft" => Some(49168),
        "materialcraft" => Some(49169),
        _ => None,
    }
}

#[derive(Default)]
pub struct Runner {
    children: HashMap<String, Vec<Child>>,
}

impl Runner {
    pub fn launch(
        &mut self,
        id: &str,
        exe: &Path,
        save_dir: &Path,
        file: Option<&Path>,
    ) -> std::io::Result<u32> {
        #[cfg(target_os = "macos")]
        {
            // Remove quarantine attribute recursively so Gatekeeper won't block downloaded apps
            let _ = Command::new("xattr").args(["-dr", "com.apple.quarantine"]).arg(exe).status();
        }

        #[cfg(target_os = "macos")]
        if exe.extension().is_some_and(|e| e.eq_ignore_ascii_case("app")) {
            let mut cmd = Command::new("open");
            cmd.arg("-n").arg(exe);
            let mut subargs = Vec::new();
            if let Some(port) = get_app_control_port(id) {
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
            if let Some(port) = get_app_control_port(id) {
                let port_str = port.to_string();
                let upper = id.to_uppercase();
                cmd.env(format!("{upper}_CONTROL_PORT"), &port_str);
                cmd.env(format!("{upper}_CONTROL_TOKEN"), COMMON_CONTROL_TOKEN);
                cmd.env("ARTCRAFT_CONTROL_PORT", &port_str);
                cmd.env("ARTCRAFT_CONTROL_TOKEN", COMMON_CONTROL_TOKEN);
            }
            let child = cmd.spawn()?;
            let pid = child.id();
            self.children.entry(id.to_string()).or_default().push(child);
            return Ok(pid);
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
        if let Some(port) = get_app_control_port(id) {
            // Pass `--control <port>` argument so the app starts its live RPC control server
            cmd.arg("--control");
            cmd.arg(port.to_string());

            let port_str = port.to_string();
            let upper = id.to_uppercase();

            // 1. App-specific control port and token (e.g. PHOTOCRAFT_CONTROL_PORT)
            cmd.env(format!("{upper}_CONTROL_PORT"), &port_str);
            cmd.env(format!("{upper}_CONTROL_TOKEN"), COMMON_CONTROL_TOKEN);

            // 2. Generic ArtCraft suite control environment variables
            cmd.env("ARTCRAFT_CONTROL_PORT", &port_str);
            cmd.env("ARTCRAFT_CONTROL_TOKEN", COMMON_CONTROL_TOKEN);

            // 3. Automation read & write sandboxes
            let root = std::env::var("SystemDrive")
                .map(|d| format!("{d}/"))
                .unwrap_or_else(|_| if cfg!(windows) { "C:/".to_string() } else { "/".to_string() });
            cmd.env(format!("{upper}_AUTOMATION_READ_ROOT"), &root);
            cmd.env(format!("{upper}_AUTOMATION_WRITE_ROOT"), &root);
            cmd.env("ARTCRAFT_AUTOMATION_READ_ROOT", &root);
            cmd.env("ARTCRAFT_AUTOMATION_WRITE_ROOT", &root);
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
        let child = cmd.spawn()?;
        let pid = child.id();
        self.children.entry(id.to_string()).or_default().push(child);
        Ok(pid)
    }

    /// Drops children that have exited and logs exit status.
    pub fn poll(&mut self) {
        for (id, list) in &mut self.children {
            list.retain_mut(|c| match c.try_wait() {
                Ok(None) => true,
                Ok(Some(status)) => {
                    log(&format!("app {id} (pid {}) exited: {status:?}", c.id()));
                    false
                }
                Err(e) => {
                    log(&format!("app {id} (pid {}) wait error: {e}", c.id()));
                    false
                }
            });
        }
        self.children.retain(|_, v| !v.is_empty());
    }

    pub fn is_running(&self, id: &str) -> bool {
        self.children.contains_key(id)
    }

    pub fn pids(&self, id: &str) -> Vec<u32> {
        self.children.get(id).map(|v| v.iter().map(Child::id).collect()).unwrap_or_default()
    }
}
