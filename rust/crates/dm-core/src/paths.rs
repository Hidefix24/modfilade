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

/// Candidate Defilade folders from the default Steam location and any library roots.
pub fn discover_game_roots() -> Vec<String> {
    let mut out = Vec::new();
    let pf = std::env::var("ProgramFiles(x86)").unwrap_or_default();
    if !pf.is_empty() {
        let cand = Path::new(&pf)
            .join("Steam")
            .join("steamapps")
            .join("common")
            .join("Defilade");
        let cand = cand.to_string_lossy().into_owned();
        if is_game_root(&cand) {
            out.push(cand);
        }
    }
    let steam = Path::new(&pf).join("Steam");
    let vdf = steam.join("steamapps").join("libraryfolders.vdf");
    for lib in steam_libraries(&vdf.to_string_lossy()) {
        let cand = Path::new(&lib)
            .join("steamapps")
            .join("common")
            .join("Defilade")
            .to_string_lossy()
            .into_owned();
        if is_game_root(&cand) && !out.contains(&cand) {
            out.push(cand);
        }
    }
    out
}

/// A picture Steam already keeps on this PC for Defilade (`library_hero.jpg`,
/// `logo.png`). Read in place, so no game art ships with the manager.
pub fn steam_art(file_name: &str) -> Option<PathBuf> {
    let pf = std::env::var("ProgramFiles(x86)").ok()?;
    let root = Path::new(&pf)
        .join("Steam/appcache/librarycache")
        .join(STEAM_APP_ID);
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
    fn discover_game_roots_returns_vec() {
        let _roots: Vec<String> = discover_game_roots();
    }
}
