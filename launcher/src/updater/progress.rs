//! Track batch completion and individual app progress.

use super::UpdateManager;

impl UpdateManager {
    // Keep the app busy until the UI has rescanned the installation and checked the executable.
    pub fn finish_update(&mut self, id: String, success: bool, msg: String) {
        self.in_progress.remove(&id);
        self.completed_count += 1;
        self.last_results.insert(id, (success, msg));
    }

    pub fn overall_result(&self) -> Option<(bool, String)> {
        self.last_results.values().min_by_key(|(success, _)| *success).cloned()
    }

    pub fn clear_results(&mut self) {
        self.last_results.clear();
        self.completed_count = 0;
    }

    pub fn get_progress(&self, app_id: &str) -> Option<(f32, String)> {
        self.progress.lock().ok().and_then(|m| m.get(app_id).cloned())
    }

    pub fn overall_progress(&self) -> Option<(f32, String)> {
        let completed = self.completed_count;
        let total = (completed + self.in_progress.len()).max(1);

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
}
