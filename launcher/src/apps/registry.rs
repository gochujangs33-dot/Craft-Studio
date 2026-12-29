//! App registry: `registry.json` schema and loading (local, synced, embedded).

#[allow(unused_imports)]
use super::*;

#[derive(Deserialize, Clone)]
pub struct Registry {
    #[allow(dead_code)] // part of the registry.json schema
    pub suite: String,
    pub apps: Vec<AppMeta>,
}

#[derive(Deserialize, Clone)]
pub struct AppMeta {
    #[serde(deserialize_with = "deserialize_app_id")]
    pub id: String,
    pub prefix: String,
    #[serde(default)]
    pub name: Option<String>,
    pub group: String,
    pub order: u32,
    /// This suite ships the app as a Windows-only addition.
    #[serde(default)]
    pub windows_only: bool,
    #[serde(default)]
    pub web_app: bool,
    /// Unpacked file sizes from clean installs, keyed by std::env::consts::OS.
    #[serde(default)]
    pub install_bytes: HashMap<String, u64>,
    pub tagline: String,
    #[serde(default)]
    pub tagline_ko: Option<String>,
    pub like: String,
    #[serde(default)]
    pub like_ko: Option<String>,
    #[serde(default)]
    pub desc_ko: Option<String>,
    #[serde(default)]
    pub desc_en: Option<String>,
    pub accent: String,
    pub repo: String,
    #[allow(dead_code)]
    pub website: String,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub extensions: Vec<String>,
    /// Optional explicit executable path relative to `apps/<id>/`.
    #[serde(default)]
    pub exe: Option<String>,
    /// Arguments that start the app's built-in MCP server via `<id>-cli`.
    /// `{saves}` is replaced with the app's SavedFiles folder.
    /// Kept in registry.json for reference; the launcher no longer writes AI-client configs.
    #[allow(dead_code)]
    #[serde(default)]
    pub mcp_args: Vec<String>,
}

// IDs are used as directory names for installation, upgrades and removal.
fn deserialize_app_id<'de, D: serde::Deserializer<'de>>(de: D) -> Result<String, D::Error> {
    let id = String::deserialize(de)?;
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')) {
        return Err(serde::de::Error::custom("invalid app directory name"));
    }
    Ok(id)
}

impl AppMeta {
    /// Bundled studios and the signed-off HTML package never use upstream executable installers.
    pub fn managed_by_launcher(&self) -> bool {
        self.id == crate::cardcraft::ID || crate::ai::pack(&self.id).is_some()
    }

    pub fn name(&self) -> String {
        if let Some(ref n) = self.name {
            n.clone()
        } else {
            format!("{}Craft", self.prefix)
        }
    }

    pub fn license_label(&self) -> &str {
        if let Some(ref l) = self.license {
            return l.as_str();
        }
        match self.id.as_str() {
            "hop" | "cutcraft" => "MIT",
            "solidcraft" => "MIT OR Apache-2.0 + Brand",
            _ => "MIT OR Apache-2.0",
        }
    }

    pub fn display_parts(&self) -> (String, String) {
        if let Some(ref n) = self.name {
            if let Some((first, second)) = n.split_once(' ') {
                return (format!("{first} "), second.to_string());
            }
            return (n.clone(), String::new());
        }
        (self.prefix.clone(), "Craft".to_string())
    }

    pub fn tagline<'a>(&'a self, lang: &str) -> &'a str {
        if lang == "ko" {
            self.tagline_ko.as_deref().unwrap_or(&self.tagline)
        } else {
            &self.tagline
        }
    }

    pub fn like<'a>(&'a self, lang: &str) -> &'a str {
        if lang == "ko" {
            self.like_ko.as_deref().unwrap_or(&self.like)
        } else {
            &self.like
        }
    }

    pub fn description<'a>(&'a self, lang: &str) -> &'a str {
        if lang == "ko" {
            self.desc_ko.as_deref().unwrap_or(self.tagline(lang))
        } else {
            self.desc_en.as_deref().unwrap_or(self.tagline(lang))
        }
    }
}

/// Returns the user-writable path for cached/synced dynamic registry.json
pub fn get_user_registry_path() -> PathBuf {
    data_dir().join("registry.json")
}

/// Loads app registry. Dynamic synchronized registry overrides embedded copy.
pub fn load_registry(exe_dir: &Path) -> Registry {
    // 1. Check next to executable first (official local release registry)
    if let Ok(s) = std::fs::read_to_string(exe_dir.join("registry.json")) {
        match serde_json::from_str::<Registry>(&s) {
            Ok(mut r) => {
                // An executable-only update can leave an older registry beside the launcher.
                let bundled: Registry = serde_json::from_str(include_str!("../../../registry.json")).unwrap();
                for app in &mut r.apps {
                    if let Some(base) = bundled.apps.iter().find(|b| b.id == app.id && b.repo == app.repo) {
                        for (os, bytes) in &base.install_bytes {
                            app.install_bytes.entry(os.clone()).or_insert(*bytes);
                        }
                    }
                }
                for extra in bundled.apps.into_iter().filter(|a| a.managed_by_launcher()) {
                    if r.apps.iter().any(|a| a.id == "photocraft") && !r.apps.iter().any(|a| a.id == extra.id) {
                        r.apps.push(extra);
                    }
                }
                return r;
            }
            Err(e) => log(&format!("registry.json next to exe is invalid: {e}")),
        }
    }
    // 2. Check user application support directory (synced from online)
    let user_reg = get_user_registry_path();
    if let Ok(s) = std::fs::read_to_string(&user_reg) {
        if let Ok(mut r) = serde_json::from_str::<Registry>(&s) {
            // An older online cache must not hide bundled apps or replace their metadata.
            let mut built_in: Registry = serde_json::from_str(include_str!("../../../registry.json")).unwrap();
            r.apps.retain(|a| !built_in.apps.iter().any(|b| b.id == a.id));
            built_in.apps.extend(r.apps);
            return built_in;
        }
    }
    // 3. Fallback to embedded copy
    serde_json::from_str(include_str!("../../../registry.json")).expect("embedded registry.json is valid")
}
