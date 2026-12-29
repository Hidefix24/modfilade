//! Turn mods on and off through DefiladeSE's own list of disabled mods.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

/// DefiladeSE looks for `mod.json` this many folders below the mod's own.
const DEPTH: usize = 2;

/// Where Defilade keeps saves and settings.
pub fn game_data_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_default()
        .join("Godot/app_userdata/Defilade")
}

pub fn config_file(game_data: &Path) -> PathBuf {
    game_data.join("defiladese_config.json")
}

/// Ids DefiladeSE gives to the mods inside a folder. Empty when it loads none.
pub fn mod_ids(folder: &Path) -> Vec<String> {
    let mut ids = Vec::new();
    collect_ids(folder, 0, &mut ids);
    ids
}

fn collect_ids(folder: &Path, depth: usize, ids: &mut Vec<String>) {
    if let Ok(text) = fs::read_to_string(folder.join("mod.json")) {
        let manifest: Value =
            serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or_default();
        if manifest.is_object() {
            ids.push(match &manifest["id"] {
                Value::String(id) => id.clone(),
                Value::Null => folder
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                other => other.to_string(),
            });
        }
        return;
    }
    if depth == DEPTH {
        return;
    }
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        if entry.path().is_dir() {
            collect_ids(&entry.path(), depth + 1, ids);
        }
    }
}

fn read(config: &Path) -> Result<Value, String> {
    let text = match fs::read_to_string(config) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(json!({})),
        Err(err) => return Err(format!("DefiladeSE's settings cannot be read: {err}")),
    };
    match serde_json::from_str(&text) {
        Ok(value @ Value::Object(_)) => Ok(value),
        _ => Err("DefiladeSE's settings file is damaged. Start the game once, then try again.".into()),
    }
}

fn listed(config: &Value) -> Vec<String> {
    config["disabled_mods"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|id| id.as_str().map(str::to_string))
        .collect()
}

pub fn disabled(config: &Path) -> Vec<String> {
    read(config).map(|c| listed(&c)).unwrap_or_default()
}

/// Turn `on` and `off` these ids, keeping every other setting in the file.
pub fn set(config: &Path, on: &[String], off: &[String]) -> Result<(), String> {
    let mut value = read(config)?;
    let mut ids = listed(&value);
    ids.retain(|id| !on.contains(id) && !off.contains(id));
    ids.extend_from_slice(off);
    value["disabled_mods"] = json!(ids);
    let text = serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?;
    // Written aside first, so a full disk cannot leave half a file.
    let draft = config.with_extension("json.new");
    config
        .parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::write(&draft, text))
        .and_then(|()| fs::rename(&draft, config))
        .map_err(|err| format!("DefiladeSE's settings cannot be saved: {err}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switches_keep_the_other_settings() {
        let dir = std::env::temp_dir().join(format!("dm-toggle-{}", std::process::id()));
        let pack = dir.join("pack");
        fs::create_dir_all(pack.join("a")).unwrap();
        fs::create_dir_all(pack.join("b")).unwrap();
        fs::write(pack.join("a/mod.json"), "\u{feff}{\"id\":\"alpha\"}").unwrap();
        fs::write(pack.join("b/mod.json"), "{}").unwrap();
        let mut ids = mod_ids(&pack);
        ids.sort();
        assert_eq!(ids, ["alpha", "b"]);

        let config = config_file(&dir);
        assert!(disabled(&config).is_empty());
        fs::write(&config, r#"{"menu_hotkey":9,"disabled_mods":["other"]}"#).unwrap();
        set(&config, &[], &ids).unwrap();
        set(&config, &["b".into()], &["alpha".into()]).unwrap();
        assert_eq!(disabled(&config), ["other", "alpha"]);
        assert!(fs::read_to_string(&config).unwrap().contains("\"menu_hotkey\": 9"));

        fs::write(&config, "{broken").unwrap();
        assert!(set(&config, &[], &ids).is_err());
        assert_eq!(fs::read_to_string(&config).unwrap(), "{broken");
        let _ = fs::remove_dir_all(&dir);
    }
}
