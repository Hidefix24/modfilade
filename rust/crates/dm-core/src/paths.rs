//! Game-folder discovery for Defilade: Steam library scan plus manual override.

use std::path::{Path, PathBuf};

pub const GAME_DOMAIN: &str = "defilade";
pub const GAME_ID: &str = "11349";
pub const STEAM_APP_ID: &str = "5246700";

/// Whether `path` looks like a Defilade install (contains Defilade.exe).
pub fn is_game_root(path: &str) -> bool {
    Path::new(path).join("Defilade.exe").exists()
}

/// Parse one `libraryfolders.vdf` "path" value: `"path"  "C:\\..."`.
/// Returns the first quoted path after the key, or None.
pub fn parse_vdf_path(text: &str) -> Option<String> {
    let needle = "\"path\"";
    let at = text.find(needle)?;
    let rest = &text[at + needle.len()..];
    let q1 = rest.find('"')?;
    let after = &rest[q1 + 1..];
    let q2 = after.find('"')?;
    let raw = &after[..q2];
    if raw.is_empty() {
        None
    } else {
        Some(raw.to_string())
    }
}

/// Find Steam library roots from the contents of a `libraryfolders.vdf` file.
pub fn steam_libraries_from_text(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let needle = "\"path\"";
    let mut rest = text;
    while let Some(found) = parse_vdf_path(rest) {
        let Some(at) = rest.find(needle) else {
            break;
        };
        rest = &rest[at + needle.len()..];
        out.push(found);
    }
    out
}

/// Find Steam library roots from a `libraryfolders.vdf` file. Empty list on any failure.
pub fn steam_libraries(vdf_path: &str) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(vdf_path) else {
        return Vec::new();
    };
    steam_libraries_from_text(&text)
}

/// Steam's own folder: the usual place, then where Windows says it is.
fn steam_dirs() -> Vec<PathBuf> {
    let usual = std::env::var("ProgramFiles(x86)")
        .ok()
        .map(|pf| Path::new(&pf).join("Steam"));
    let registered = windows_registry::CURRENT_USER
        .open(r"Software\Valve\Steam")
        .and_then(|key| key.get_string("SteamPath"))
        .ok()
        .map(|dir| PathBuf::from(dir.replace('/', r"\")));
    usual.into_iter().chain(registered).collect()
}

/// Defilade folders in Steam's own library and in every other one it lists.
pub fn discover_game_roots() -> Vec<String> {
    game_roots_in(&steam_dirs())
}

fn game_roots_in(steam_dirs: &[PathBuf]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for steam in steam_dirs {
        let vdf = steam.join("steamapps").join("libraryfolders.vdf");
        // The file escapes its backslashes.
        let libraries = steam_libraries(&vdf.to_string_lossy())
            .into_iter()
            .map(|lib| PathBuf::from(lib.replace(r"\\", r"\")));
        for library in libraries.chain([steam.clone()]) {
            let root = library
                .join("steamapps")
                .join("common")
                .join("Defilade")
                .to_string_lossy()
                .into_owned();
            if is_game_root(&root) && !out.iter().any(|known| known.eq_ignore_ascii_case(&root)) {
                out.push(root);
            }
        }
    }
    out
}

/// A picture Steam already keeps on this PC for Defilade (`library_hero.jpg`,
/// `logo.png`). Read in place, so no game art ships with the manager.
pub fn steam_art(file_name: &str) -> Option<PathBuf> {
    steam_dirs().iter().find_map(|steam| art_in(steam, file_name))
}

fn art_in(steam: &Path, file_name: &str) -> Option<PathBuf> {
    let root = steam.join("appcache/librarycache").join(STEAM_APP_ID);
    let direct = root.join(file_name);
    if direct.is_file() {
        return Some(direct);
    }
    std::fs::read_dir(root)
        .ok()?
        .flatten()
        .map(|entry| entry.path().join(file_name))
        .find(|path| path.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_vdf_path() {
        assert_eq!(
            parse_vdf_path("\"path\"  \"D:\\\\Games\\\\Steam\""),
            Some("D:\\\\Games\\\\Steam".to_string())
        );
        assert_eq!(
            parse_vdf_path("\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\""),
            Some("C:\\\\Program Files (x86)\\\\Steam".to_string())
        );
    }

    #[test]
    fn vdf_path_missing_quote_is_none() {
        assert_eq!(parse_vdf_path("\"path\"  \"D:\\\\Games\\\\Steam"), None);
        assert_eq!(parse_vdf_path("\"path\""), None);
        assert_eq!(parse_vdf_path("no key here"), None);
    }

    #[test]
    fn vdf_path_empty_is_none() {
        assert_eq!(parse_vdf_path("\"path\"  \"\""), None);
        assert_eq!(parse_vdf_path(""), None);
    }

    #[test]
    fn steam_libraries_reads_fixture() {
        let fixture = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
	}
	"1"
	{
		"path"		"D:\\Games\\SteamLibrary"
	}
}
"#;
        assert_eq!(
            steam_libraries_from_text(fixture),
            vec![
                r"C:\\Program Files (x86)\\Steam".to_string(),
                r"D:\\Games\\SteamLibrary".to_string()
            ]
        );
        assert!(steam_libraries("Z:\\no\\such\\libraryfolders.vdf").is_empty());
    }

    #[test]
    fn game_is_found_in_a_second_steam_library() {
        let base = std::env::temp_dir().join(format!("dm-steam-{}", std::process::id()));
        let (steam, library) = (base.join("steam"), base.join("library"));
        let game = library.join("steamapps").join("common").join("Defilade");
        std::fs::create_dir_all(steam.join("steamapps")).unwrap();
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(game.join("Defilade.exe"), b"").unwrap();
        let escaped = library.to_string_lossy().replace('\\', r"\\");
        let vdf = format!("\"0\" {{ \"path\" \"{escaped}\" }}");
        std::fs::write(steam.join("steamapps/libraryfolders.vdf"), vdf).unwrap();
        let roots = game_roots_in(&[steam.clone(), steam]);
        let _ = std::fs::remove_dir_all(&base);
        assert_eq!(roots, [game.to_string_lossy()]);
    }
}
