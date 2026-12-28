//! Auto-detect a file the player downloads from the Nexus website.
//!
//! When a download is blocked by Nexus, the manager opens the mod page.
//! Before that, it takes a snapshot of the watch folder (usually Downloads).
//! A timer then looks for a *new* .zip/.pck file that is no longer growing
//! (same size and modification time across two polls), and installs it. Files
//! that were already there are never picked up, and in-progress downloads
//! (`.crdownload` / `.part`) are ignored.

use std::path::PathBuf;
use std::time::UNIX_EPOCH;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WatchFile {
    pub name: String,
    pub len: u64,
    pub modified_ns: i64,
}

/// One entry of a folder snapshot: only regular files with a size/mtime.
pub fn snapshot(dir: &str) -> Vec<WatchFile> {
    let Ok(listing) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in listing.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let modified_ns = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos() as i64)
            .unwrap_or(0);
        out.push(WatchFile {
            name,
            len: meta.len(),
            modified_ns,
        });
    }
    out
}

/// The watch folder: the player's config, falling back to `~/Downloads`.
pub fn watch_folder(config_watch_folder: &str) -> PathBuf {
    if !config_watch_folder.is_empty() {
        return PathBuf::from(config_watch_folder);
    }
    match dirs::home_dir() {
        Some(home) => home.join("Downloads"),
        None => PathBuf::new(),
    }
}

/// Names that are worth installing.
pub fn is_installable(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.ends_with(".zip") || lower.ends_with(".pck")
}

/// Names that are still downloading (partial downloads must be ignored).
pub fn is_partial(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.ends_with(".crdownload") || lower.ends_with(".part") || lower.ends_with(".download")
}

pub fn find_in_snapshot(snapshot: &[WatchFile], name: &str) -> Option<WatchFile> {
    snapshot.iter().find(|f| f.name == name).cloned()
}

/// Files present in `now` but absent from `before`, excluding partial
/// downloads. Already-present files are never returned.
pub fn new_installable(before: &[WatchFile], now: &[WatchFile]) -> Vec<WatchFile> {
    now.iter()
        .filter(|f| !is_partial(&f.name) && is_installable(&f.name))
        .filter(|f| find_in_snapshot(before, &f.name).is_none())
        .cloned()
        .collect()
}

/// A file counts as finished only when two consecutive polls agree on both
/// size and modification time.
pub fn stable(prev: Option<&WatchFile>, now: Option<&WatchFile>) -> bool {
    match (prev, now) {
        (Some(p), Some(n)) => p.len == n.len && p.modified_ns == n.modified_ns,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(name: &str, len: u64, modified_ns: i64) -> WatchFile {
        WatchFile {
            name: name.to_string(),
            len,
            modified_ns,
        }
    }

    #[test]
    fn new_installable_returns_only_new_files() {
        let before = vec![f("old.zip", 10, 1)];
        let now = vec![f("old.zip", 10, 1), f("new.zip", 20, 2)];
        let found = new_installable(&before, &now);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "new.zip");
    }

    #[test]
    fn new_installable_ignores_partial_and_non_installable() {
        let now = vec![f("x.crdownload", 1, 1), f("notes.txt", 1, 1)];
        let found = new_installable(&[], &now);
        assert!(found.is_empty());
    }

    #[test]
    fn stable_requires_matching_size_and_mtime() {
        let a = f("x.zip", 42, 100);
        let b = f("x.zip", 42, 100);
        assert!(stable(Some(&a), Some(&b)));
        let growing = f("x.zip", 43, 100);
        assert!(!stable(Some(&a), Some(&growing)));
        assert!(!stable(None, Some(&b)));
    }
}
