//! Persisted launcher state (`state.json`), timestamps and the launcher log.

#[allow(unused_imports)]
use super::*;

#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct State {
    #[serde(default)]
    pub last_opened: HashMap<String, u64>,
    #[serde(default)]
    pub table_view: bool,
    /// 0 = suite order, 1 = name, 2 = recently opened
    #[serde(default)]
    pub sort: u8,
    #[serde(default)]
    pub minimize_on_open: bool,
    #[serde(default = "default_lang")]
    pub language: String, // "ko" or "en"
    #[serde(default)]
    pub custom_saves_dir: Option<String>,
    #[serde(default)]
    pub install_roots: HashMap<String, PathBuf>,
    #[serde(default)]
    pub model_root: Option<PathBuf>,
    /// Custom user-specified GitHub repos per app (e.g. "myusername/cutcraft")
    #[serde(default)]
    pub custom_repos: HashMap<String, String>,
    #[serde(default)]
    pub web_shortcuts: std::collections::HashSet<String>,
    #[serde(default)]
    pub disabled_apps: std::collections::HashSet<String>,
}

fn default_lang() -> String {
    "ko".to_string()
}

impl Default for State {
    fn default() -> Self {
        Self {
            last_opened: HashMap::new(),
            table_view: false,
            sort: 0,
            minimize_on_open: false,
            language: "ko".to_string(),
            custom_saves_dir: None,
            install_roots: HashMap::new(),
            model_root: None,
            custom_repos: HashMap::new(),
            web_shortcuts: Default::default(),
            disabled_apps: std::collections::HashSet::new(),
        }
    }
}

// Each test runs in a separate thread. A process-wide test profile allowed unrelated
// launchers to race while replacing state.json, especially on Windows.
#[cfg(test)]
pub fn data_dir() -> PathBuf {
    thread_local! {
        static PROFILE: tempfile::TempDir = tempfile::Builder::new()
            .prefix("ArtCraftStudio-test-").tempdir().expect("create test profile");
    }
    PROFILE.with(|dir| dir.path().to_path_buf())
}

#[cfg(not(test))]
pub fn data_dir() -> PathBuf {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("ArtCraftStudio")
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .map(|h| h.join("Library/Application Support/ArtCraftStudio"))
            .unwrap_or_else(|| std::env::temp_dir().join("ArtCraftStudio"))
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .map(|h| h.join(".local/share"))
                    .unwrap_or_else(std::env::temp_dir)
            })
            .join("ArtCraftStudio")
    }
}

impl State {
    pub fn load() -> Self {
        std::fs::read_to_string(data_dir().join("state.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Err(err) = self.try_save() {
            log(&format!("Could not save launcher settings: {err}"));
        }
    }

    pub fn try_save(&self) -> std::io::Result<()> {
        self.write_to(&data_dir())
    }

    fn write_to(&self, dir: &Path) -> std::io::Result<()> {
        // A failed write (e.g. a full drive) must leave the previous location map readable.
        std::fs::create_dir_all(dir)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer_pretty(&mut file, self)?;
        file.as_file().sync_all()?;
        file.persist(dir.join("state.json"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parallel_test_launchers_do_not_share_settings() {
        let state = State { language: "en".into(), ..State::default() };
        state.try_save().unwrap();
        let other = std::thread::spawn(|| {
            State::default().try_save().unwrap();
            data_dir()
        }).join().unwrap();
        assert_ne!(data_dir(), other);
        assert_eq!(State::load().language, "en");
    }

    #[test]
    fn replaces_old_settings_without_leaving_temporary_files() {
        let root = tempfile::tempdir().unwrap();
        let mut state = State::default();
        state.write_to(root.path()).unwrap();
        state.install_roots.insert("editor".into(), root.path().join("외장 SSD"));
        state.write_to(root.path()).unwrap();
        let saved = std::fs::read(root.path().join("state.json")).unwrap();
        assert!(serde_json::from_slice::<State>(&saved).unwrap() == state);
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
    }
}

pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[allow(dead_code)]
pub fn now_millis() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

pub fn log_path() -> PathBuf {
    data_dir().join("logs").join("launcher.log")
}

pub fn log(msg: &str) {
    let path = log_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "[{}] {msg}", now_secs());
    }
}
