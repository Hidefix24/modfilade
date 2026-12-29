//! Copies of the player's campaign, battles and settings, taken before a game with mods.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const KEEP: usize = 10;
/// Logs, caches, mods and DefiladeSE's settings (its on/off list lives there).
const SKIP: [&str; 9] = [
    "logs",
    "play_logs",
    "mods",
    "sentry",
    "sentry.dat",
    "shader_cache",
    "vulkan",
    "defiladese_config.json",
    "defiladese_config.json.new",
];

/// Files under `root`, relative and sorted. `skip` applies to the first level only.
fn files(root: &Path, skip: &[&str]) -> io::Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    let mut folders = vec![PathBuf::new()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(root.join(&folder))? {
            let entry = entry?;
            let name = entry.file_name();
            let top = folder.as_os_str().is_empty();
            if top && skip.iter().any(|s| name.eq_ignore_ascii_case(s)) {
                continue;
            }
            let kind = entry.file_type()?;
            if kind.is_dir() {
                folders.push(folder.join(name));
            } else if kind.is_file() {
                out.push(folder.join(name));
            }
        }
    }
    out.sort();
    Ok(out)
}

fn copy(from: &Path, to: &Path, names: &[PathBuf]) -> io::Result<()> {
    for name in names {
        let target = to.join(name);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(from.join(name), target)?;
    }
    Ok(())
}

fn same(a: &Path, b: &Path, names: &[PathBuf]) -> io::Result<bool> {
    if files(b, &[])? != names {
        return Ok(false);
    }
    for name in names {
        let (x, y) = (a.join(name), b.join(name));
        if fs::metadata(&x)?.len() != fs::metadata(&y)?.len() || fs::read(x)? != fs::read(y)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Backups as seconds since 1970, newest first.
pub fn list(store: &Path) -> Vec<u64> {
    let mut out: Vec<u64> = fs::read_dir(store)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.parse().ok())
        .collect();
    out.sort_unstable_by(|a, b| b.cmp(a));
    out
}

/// Copy the game's data unless the newest backup already holds the same.
fn add(game_data: &Path, store: &Path) -> io::Result<()> {
    if !game_data.is_dir() {
        return Ok(()); // The game never ran: nothing to lose yet.
    }
    let names = files(game_data, &SKIP)?;
    let newest = list(store).first().copied();
    if names.is_empty() {
        return Ok(());
    }
    if let Some(last) = newest {
        if same(game_data, &store.join(last.to_string()), &names)? {
            return Ok(());
        }
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let stamp = now.max(newest.map_or(0, |n| n + 1));
    let draft = store.join("unfinished");
    let _ = fs::remove_dir_all(&draft);
    copy(game_data, &draft, &names)?;
    fs::rename(draft, store.join(stamp.to_string()))
}

pub fn backup(game_data: &Path, store: &Path) -> io::Result<()> {
    add(game_data, store)?;
    for old in list(store).into_iter().skip(KEEP) {
        let _ = fs::remove_dir_all(store.join(old.to_string()));
    }
    Ok(())
}

/// Put a backup back. The current state is copied first, so this can be undone.
pub fn restore(game_data: &Path, store: &Path, stamp: u64) -> io::Result<()> {
    let from = store.join(stamp.to_string());
    let names = files(&from, &[])?;
    add(game_data, store)?;
    copy(&from, game_data, &names)?;
    for extra in files(game_data, &SKIP)? {
        if !names.contains(&extra) {
            fs::remove_file(game_data.join(extra))?;
        }
    }
    Ok(())
}

/// "3 hours ago"
pub fn age(stamp: u64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let minutes = now.saturating_sub(stamp) / 60;
    let (n, unit) = match minutes {
        0 => return "Just now".into(),
        1..60 => (minutes, "minute"),
        60..1440 => (minutes / 60, "hour"),
        _ => (minutes / 1440, "day"),
    };
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_restore_brings_saves_back_and_can_be_undone() {
        let base = std::env::temp_dir().join(format!("dm-saves-{}", std::process::id()));
        let (game, store) = (base.join("game"), base.join("store"));
        backup(&game, &store).unwrap();
        assert!(list(&store).is_empty());

        fs::create_dir_all(game.join("campaign")).unwrap();
        fs::create_dir_all(game.join("logs")).unwrap();
        fs::write(game.join("campaign/one.sav"), "good").unwrap();
        fs::write(game.join("logs/a.log"), "log").unwrap();
        fs::write(game.join("defiladese_config.json"), "{}").unwrap();
        backup(&game, &store).unwrap();
        backup(&game, &store).unwrap();
        let first = list(&store);
        assert_eq!(first.len(), 1, "same content must not be copied twice");
        assert!(!store.join(first[0].to_string()).join("logs").exists());

        fs::write(game.join("campaign/one.sav"), "oops").unwrap();
        fs::write(game.join("campaign/two.sav"), "new").unwrap();
        restore(&game, &store, first[0]).unwrap();
        assert_eq!(fs::read_to_string(game.join("campaign/one.sav")).unwrap(), "good");
        assert!(!game.join("campaign/two.sav").exists());
        assert!(game.join("logs/a.log").exists() && game.join("defiladese_config.json").exists());

        restore(&game, &store, list(&store)[0]).unwrap();
        assert_eq!(fs::read_to_string(game.join("campaign/one.sav")).unwrap(), "oops");
        assert!(game.join("campaign/two.sav").exists());

        for n in 0..KEEP + 3 {
            fs::write(game.join("campaign/one.sav"), n.to_string()).unwrap();
            backup(&game, &store).unwrap();
        }
        assert_eq!(list(&store).len(), KEEP);
        let _ = fs::remove_dir_all(&base);
    }
}
