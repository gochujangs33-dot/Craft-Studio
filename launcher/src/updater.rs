//! Coordinates version checks, installations and events from background workers.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

mod check;
mod install;
mod manifest;
mod network;
mod progress;
mod scripts;
mod versions;
#[cfg(test)]
mod tests;

pub(crate) use network::fetch_url_string;
pub(crate) use network::silent_command;
pub use versions::{is_newer, pending_update, UpdateSource};

/// The suite repository: its `version.json` lists the versions the user has published ("my GitHub").
pub const SUITE_REPO: &str = "gochujangs33-dot/Craft-Studio";

pub struct UpdateManager {
    sender: Sender<(String, bool, String)>,
    receiver: Receiver<(String, bool, String)>,
    in_progress: HashSet<String>,
    /// Versions from the user's own GitHub (suite `version.json`, suite releases, linked repos).
    latest_versions: Arc<Mutex<HashMap<String, String>>>,
    /// Latest releases of the original repositories, filled only by a check from the update center.
    upstream_versions: Arc<Mutex<HashMap<String, String>>>,
    progress: Arc<Mutex<HashMap<String, (f32, String)>>>,
    last_results: HashMap<String, (bool, String)>,
    completed_count: usize,
    pub is_checking: bool,
}

impl UpdateManager {
    pub fn new(exe_dir: PathBuf) -> Self {
        let (sender, receiver) = channel();
        let initial_versions = Self::read_local_manifest(&exe_dir);
        Self {
            sender,
            receiver,
            in_progress: HashSet::new(),
            latest_versions: Arc::new(Mutex::new(initial_versions)),
            upstream_versions: Arc::new(Mutex::new(HashMap::new())),
            progress: Arc::new(Mutex::new(HashMap::new())),
            last_results: HashMap::new(),
            completed_count: 0,
            is_checking: false,
        }
    }

    pub fn is_updating(&self, app_id: &str) -> bool {
        self.in_progress.contains(app_id)
    }

    pub fn has_active_updates(&self) -> bool {
        !self.in_progress.is_empty()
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
