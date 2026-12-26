//! On-demand installs. Track IDs across rescans, and never launch apps as a side effect.
use super::*;
use std::collections::{HashSet, VecDeque};

#[derive(Default)]
pub(super) struct InstallQueue {
    selected: HashSet<String>,
    pending: VecDeque<String>,
    active: HashSet<String>,
    failed: HashMap<String, String>,
    completed: usize,
}

impl InstallQueue {
    fn busy(&self, id: &str) -> bool {
        self.active.contains(id) || self.pending.iter().any(|key| key == id)
    }

    pub(super) fn running(&self) -> bool {
        !self.pending.is_empty() || !self.active.is_empty()
    }

    fn enqueue(&mut self, ids: Vec<String>) {
        if !self.running() {
            self.completed = 0;
        }
        for id in ids {
            if !self.busy(&id) {
                self.selected.remove(&id);
                self.failed.remove(&id);
                self.pending.push_back(id);
            }
        }
    }

    fn next(&mut self) -> Option<String> {
        if self.active.len() >= 2 {
            return None;
        }
        let id = self.pending.pop_front()?;
        self.active.insert(id.clone());
        Some(id)
    }

    pub(super) fn finish(&mut self, id: &str, success: bool, msg: &str) {
        if self.active.remove(id) {
            self.completed += 1;
            if !success {
                self.failed.insert(id.to_owned(), msg.to_owned());
                self.selected.insert(id.to_owned());
            }
        }
    }
}

impl Launcher {
    pub(super) fn installed(&self, e: &AppEntry) -> bool {
        !self.is_disabled(&e.meta.id)
            && !self.installs.busy(&e.meta.id)
            && (e.exe.is_some() || (e.meta.web_app && self.state.web_shortcuts.contains(&e.meta.id)))
    }

    pub(super) fn installed_count(&self) -> usize {
        self.entries.iter().filter(|e| self.installed(e)).count()
    }

    pub(super) fn enqueue_installs(&mut self, ids: Vec<String>) {
        if self.self_updating {
            return;
        }
        let targets = ids
            .into_iter()
            .filter(|id| {
                self.entries.iter().any(|e| e.meta.id == *id && !self.installed(e)) && !self.updater.is_updating(id)
            })
            .collect();
        self.installs.enqueue(targets);
        self.start_queued_installs();
    }

    pub(super) fn start_queued_installs(&mut self) {
        while let Some(id) = self.installs.next() {
            let Some(e) = self.entries.iter().find(|e| e.meta.id == id) else {
                let message = if self.is_ko() {
                    "목록에서 사라진 앱입니다."
                } else {
                    "App no longer listed"
                };
                self.installs.finish(&id, false, message);
                continue;
            };
            // Re-enable a local custom build or web shortcut without overwriting files.
            if e.exe.as_ref().is_some_and(|path| path.exists()) || e.meta.web_app {
                if e.meta.web_app && e.exe.is_none() {
                    self.state.web_shortcuts.insert(id.clone());
                }
                self.state.disabled_apps.remove(&id);
                self.installs.finish(&id, true, "");
                if e.exe.is_some() && !cfg!(test) {
                    let _ = crate::assoc::register_all(&self.active_entries());
                }
                continue;
            }
            let repo = self.state.custom_repos.get(&id).unwrap_or(&e.meta.repo);
            let dir = e.dir.clone();
            if let Err(err) = apps::prepare_install(&dir, &id, self.state.install_roots.contains_key(&id)) {
                self.installs.finish(&id, false, &err.to_string());
                continue;
            }
            if crate::ai::pack(&id).is_some() {
                match crate::ai::install(&dir, &id) {
                    Ok(()) => {
                        self.state.disabled_apps.remove(&id);
                        self.installs.finish(&id, true, "");
                        self.rescan_locations();
                    }
                    Err(err) => self.installs.finish(&id, false, &err.to_string()),
                }
                continue;
            }
            self.updater
                .update_app(&id, repo, &dir, crate::updater::UpdateSource::Mine);
        }
    }

    fn catalog_choices(&self) -> (Vec<usize>, HashSet<String>, Vec<String>) {
        let missing: Vec<_> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| !self.installed(e))
            .map(|(i, _)| i)
            .collect();
        let mut eligible = HashSet::new();
        let mut all = Vec::new();
        for &i in &missing {
            let id = &self.entries[i].meta.id;
            if !self.installs.busy(id) && !self.updater.is_updating(id) && !self.self_updating {
                eligible.insert(id.clone());
                // A deliberate uninstall is restored only with an explicit selection.
                if !self.is_disabled(id) {
                    all.push(id.clone());
                }
            }
        }
        (missing, eligible, all)
    }
}

mod list;
#[cfg(test)]
mod tests;
