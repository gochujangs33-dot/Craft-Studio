//! Version comparison and release source priority.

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
