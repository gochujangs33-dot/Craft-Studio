//! Per-install control tokens, port allocation and project roots.

use super::*;

/// The fixed token older releases shipped in source. Never accepted as a stored token, so an
/// install that still has it (or a hand-copied one) gets a fresh random token instead.
pub const LEGACY_CONTROL_TOKEN: &str =
    "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// File (inside the launcher's per-user data dir) that holds this installation's control token.
pub const CONTROL_TOKEN_FILE: &str = "control.token";

/// Control-RPC token shared by the launcher, the Craft apps it starts and their MCP bridges.
///
/// It is random per installation (32 bytes from the OS CSPRNG, hex-encoded) and stored in
/// `data_dir()/control.token` so MCP configs written into AI clients stay valid across launcher
/// restarts. Only processes running as this user can read it, unlike the old compile-time
/// constant that every local process knew.
pub fn control_token() -> &'static str {
    static TOKEN: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    TOKEN.get_or_init(|| load_or_create_control_token(&data_dir().join(CONTROL_TOKEN_FILE)))
}

fn is_valid_control_token(t: &str) -> bool {
    t.len() == 64 && t.bytes().all(|b| b.is_ascii_hexdigit()) && !t.eq_ignore_ascii_case(LEGACY_CONTROL_TOKEN)
}

/// Reads the token stored at `path`, or creates, stores and returns a new random one.
pub(crate) fn load_or_create_control_token(path: &Path) -> String {
    if let Ok(s) = std::fs::read_to_string(path) {
        let t = s.trim();
        if is_valid_control_token(t) {
            return t.to_ascii_lowercase();
        }
    }

    let mut bytes = [0u8; 32];
    getrandom::getrandom(&mut bytes).expect("OS random number generator unavailable");
    let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();

    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    match write_private_file(path, token.as_bytes()) {
        Ok(()) => log("created a new per-install control token"),
        // The token still works for this session; it is regenerated (and stale MCP configs
        // refreshed) on the next start.
        Err(e) => log(&format!("could not store control token at {}: {e}", path.display())),
    }
    token
}

/// Writes `data` to `path`, readable only by the current user on Unix (mode 0600). On Windows
/// the file lives under %APPDATA%, whose ACL already limits it to the user.
fn write_private_file(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(path)?;
    f.write_all(data)
}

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

/// Control port for a new instance of `id`.
///
/// The first instance gets the app's fixed port (the one MCP bridges talk to). If that port is already taken, typically by another window of the same app, the new
/// instance gets a free OS-assigned port instead: with the same port it would fail to bind
/// ("os error 10048") and run without any control channel.
pub fn instance_control_port(id: &str) -> Option<u16> {
    let fixed = get_app_control_port(id)?;
    let selected = choose_control_port(fixed, bind_port)?;
    if selected != fixed {
        log(&format!("{id}: control port {fixed} is in use, giving this instance port {selected}"));
    }
    Some(selected)
}

fn choose_control_port(fixed: u16, mut bind: impl FnMut(u16) -> Option<u16>) -> Option<u16> {
    bind(fixed).or_else(|| bind(0))
}

fn bind_port(port: u16) -> Option<u16> {
    std::net::TcpListener::bind(("127.0.0.1", port)).ok()?.local_addr().ok().map(|addr| addr.port())
}

/// Folder Craft apps may read and write through automation (control RPC / MCP): the
/// SavedFiles base that holds every app's work folder (`save_dir` is `<base>/<AppName>`).
/// The whole base, not just this app's folder, so a document saved by one app can be opened
/// by another. Follows a custom SavedFiles location.
pub fn automation_root(save_dir: &Path) -> PathBuf {
    save_dir
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(save_dir)
        .to_path_buf()
}

/// Sets the automation read/write root env vars for `id` on `cmd`. Automation used to get the
/// whole system drive, letting any connected AI client read or overwrite any file on it.
pub(super) fn set_automation_roots(cmd: &mut Command, id: &str, save_dir: &Path) {
    let root = automation_root(save_dir);
    let upper = id.to_uppercase();
    cmd.env(format!("{upper}_AUTOMATION_READ_ROOT"), &root);
    cmd.env(format!("{upper}_AUTOMATION_WRITE_ROOT"), &root);
    cmd.env("ARTCRAFT_AUTOMATION_READ_ROOT", &root);
    cmd.env("ARTCRAFT_AUTOMATION_WRITE_ROOT", &root);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automation_root_is_the_savedfiles_base() {
        let base = Path::new("D:/Work/SavedFiles");
        assert_eq!(automation_root(&base.join("PhotoCraft")), base);
        // Defensive: a bare folder name has no parent to widen to.
        assert_eq!(automation_root(Path::new("SavedFiles")), Path::new("SavedFiles"));
    }

    #[test]
    fn busy_fixed_port_falls_back_to_a_free_one() {
        let fixed = get_app_control_port("materialcraft").unwrap();
        // Test fixed-port preference without dropping a listener and racing other processes.
        assert_eq!(choose_control_port(fixed, Some), Some(fixed));
        let mut tried = Vec::new();
        let selected = choose_control_port(fixed, |port| {
            tried.push(port);
            (port == 0).then_some(50123)
        });
        assert_eq!(tried, [fixed, 0]);
        assert_eq!(selected, Some(50123));
        assert_eq!(choose_control_port(fixed, |_| None), None);

        // Hold a real busy loopback port throughout the fallback probe.
        let held = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let busy = held.local_addr().unwrap().port();
        let other = choose_control_port(busy, bind_port).unwrap();
        assert_ne!(other, busy);
        assert_ne!(other, 0);
        assert_eq!(instance_control_port("not-a-craft-app"), None);
    }

    fn temp_token_path(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("artcraft_token_test_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("control.token")
    }

    #[test]
    fn creates_random_token_and_reuses_it() {
        let path = temp_token_path("create");
        let first = load_or_create_control_token(&path);
        assert!(is_valid_control_token(&first));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), first);
        assert_eq!(load_or_create_control_token(&path), first, "stored token must be reused");

        let other = load_or_create_control_token(&temp_token_path("create2"));
        assert_ne!(first, other, "two installs must not share a token");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn replaces_legacy_or_malformed_token() {
        for (tag, bad) in [("legacy", LEGACY_CONTROL_TOKEN), ("short", "abc123"), ("nonhex", &"zz".repeat(32))] {
            let path = temp_token_path(tag);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, bad).unwrap();
            let t = load_or_create_control_token(&path);
            assert!(is_valid_control_token(&t), "{tag}: got {t}");
            assert_ne!(t, bad);
            let _ = std::fs::remove_dir_all(path.parent().unwrap());
        }
    }

    #[cfg(unix)]
    #[test]
    fn token_file_is_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let path = temp_token_path("perm");
        load_or_create_control_token(&path);
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
