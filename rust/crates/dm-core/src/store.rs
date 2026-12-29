//! Local storage for Modfilade: the player's config and the
//! install registry, kept in a `data/` folder next to the executable
//! (ADR 0003). The game folder is never used for manager files.

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub api_key: String,
    pub game_root: String,
    pub watch_folder: String,
    /// Freeze the animated battlefield and transitions.
    pub still: bool,
    /// Show the first-launch page until the player finishes it.
    pub setup_pending: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RegistryEntry {
    pub mod_id: u64,
    pub name: String,
    pub kind: String,
    pub folder: String,
    pub version: String,
    /// Nexus file that was installed; 0 when unknown.
    pub file_id: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Registry {
    pub entries: Vec<RegistryEntry>,
}

/// Folder that holds config.json and registry.json. Falls back to `data`
/// relative to the current directory when the executable path is unavailable.
pub fn data_dir() -> String {
    let Ok(self_path) = std::env::current_exe() else {
        return "data".to_string();
    };
    let parent = self_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| Path::new(".").to_path_buf());
    parent.join("data").to_string_lossy().into_owned()
}

pub fn config_path() -> String {
    Path::new(&data_dir())
        .join("config.json")
        .to_string_lossy()
        .into_owned()
}

pub fn registry_path() -> String {
    Path::new(&data_dir())
        .join("registry.json")
        .to_string_lossy()
        .into_owned()
}

pub fn load_config() -> Config {
    let Ok(text) = std::fs::read_to_string(config_path()) else {
        return Config::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

pub fn save_config(config: &Config) -> bool {
    std::fs::create_dir_all(data_dir()).is_ok()
        && serde_json::to_string(config)
            .ok()
            .and_then(|json| std::fs::write(config_path(), json).ok())
            .is_some()
}

pub fn load_registry() -> Registry {
    let Ok(text) = std::fs::read_to_string(registry_path()) else {
        return Registry::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

pub fn save_registry(registry: &Registry) -> bool {
    std::fs::create_dir_all(data_dir()).is_ok()
        && serde_json::to_string(registry)
            .ok()
            .and_then(|json| std::fs::write(registry_path(), json).ok())
            .is_some()
}

/// Record (or replace) the entry for a mod by id.
pub fn upsert(registry: Registry, entry: RegistryEntry) -> Registry {
    let mut entries: Vec<RegistryEntry> = registry
        .entries
        .into_iter()
        .filter(|e| e.mod_id != entry.mod_id)
        .collect();
    entries.push(entry);
    Registry { entries }
}

/// Remove the entry for a mod by id.
pub fn remove_entry(registry: Registry, mod_id: u64) -> Registry {
    let entries = registry
        .entries
        .into_iter()
        .filter(|e| e.mod_id != mod_id)
        .collect();
    Registry { entries }
}

/// Look up a registry entry by mod id.
pub fn find_entry(registry: &Registry, mod_id: u64) -> Option<RegistryEntry> {
    registry
        .entries
        .iter()
        .find(|e| e.mod_id == mod_id)
        .cloned()
}

/// Whether the registry says DefiladeSE (mod #3) is installed.
pub fn defiladese_installed(registry: &Registry) -> bool {
    find_entry(registry, 3).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(mod_id: u64, name: &str) -> RegistryEntry {
        RegistryEntry {
            mod_id,
            name: name.to_string(),
            kind: "standard".to_string(),
            folder: name.to_string(),
            version: "1.0".to_string(),
            file_id: 0,
        }
    }

    #[test]
    fn upsert_replaces_by_id() {
        let reg = upsert(Registry::default(), entry(7, "Old"));
        assert_eq!(reg.entries.len(), 1);
        let reg = upsert(reg, entry(7, "New"));
        assert_eq!(reg.entries.len(), 1);
        assert_eq!(reg.entries[0].name, "New");
        let reg = upsert(reg, entry(8, "Other"));
        assert_eq!(reg.entries.len(), 2);
    }

    #[test]
    fn remove_and_find_round_trip() {
        let reg = upsert(Registry::default(), entry(7, "Seven"));
        assert_eq!(find_entry(&reg, 7).map(|e| e.name), Some("Seven".to_string()));
        assert!(find_entry(&reg, 8).is_none());
        let reg = remove_entry(reg, 7);
        assert!(find_entry(&reg, 7).is_none());
        assert!(reg.entries.is_empty());
    }

    #[test]
    fn defiladese_installed_only_for_id_3() {
        assert!(!defiladese_installed(&Registry::default()));
        assert!(!defiladese_installed(&upsert(
            Registry::default(),
            entry(2, "Not SE")
        )));
        assert!(defiladese_installed(&upsert(
            Registry::default(),
            entry(3, "DefiladeSE")
        )));
    }

    #[test]
    fn config_defaults_round_trip() {
        let cfg = Config::default();
        let json = serde_json::to_string(&cfg).unwrap();
        assert_eq!(serde_json::from_str::<Config>(&json).unwrap(), cfg);
    }
}
