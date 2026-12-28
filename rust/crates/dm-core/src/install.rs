//! Install logic: decide where an archive belongs, extract it safely, and
//! restore the game when a mod is uninstalled. Pure decisions live in
//! `classify` / `sanitize_folder`; filesystem writes happen in `install_*` /
//! `uninstall_*`.

use std::fmt;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use zip::ZipArchive;

pub const SENTRY_DLL: &str = "libsentry.windows.release.x86_64.dll";
pub const SENTRY_ORIG: &str = "libsentry_orig.dll";
pub const DEFILADE_SE_FOLDER: &str = "DefiladeSE";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallKind {
    /// Extract under `<game>/mods/<folder>`.
    Standard { folder: String },
    /// Extract under `<game>` (DefiladeSE: DLL + `mods/DefiladeSE/`).
    GameRoot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallError {
    /// An entry path escapes the destination (traversal, absolute, drive).
    UnsafePath { entry: String },
    /// A path that must be a directory is a file, or vice versa.
    BadLayout { detail: String },
    /// The zip could not be read (bad archive, checksum, unsupported feature).
    BadArchive { detail: String },
    /// The source file is neither a zip nor a `.pck`.
    UnknownFormat { detail: String },
    Io { detail: String },
}

pub fn describe_install(err: &InstallError) -> String {
    match err {
        InstallError::UnsafePath { entry } => format!("Unsafe path in archive: {entry}"),
        InstallError::BadLayout { detail } => format!("Unexpected archive layout: {detail}"),
        InstallError::BadArchive { detail } => format!("Archive is damaged or unsupported: {detail}"),
        InstallError::UnknownFormat { detail } => format!("Unknown file format: {detail}"),
        InstallError::Io { detail } => format!("File problem: {detail}"),
    }
}

impl fmt::Display for InstallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&describe_install(self))
    }
}

impl std::error::Error for InstallError {}

/// Entry names are zip-style (`/` separators). A safe entry is relative,
/// non-empty, not a drive/absolute path, contains no `..`/`.` segment, and on
/// Windows also no backslash (which the OS would treat as a separator).
pub fn safe_entry(entry: &str) -> bool {
    if entry.is_empty() {
        return false;
    }
    if entry.starts_with('/') || entry.starts_with('\\') {
        return false;
    }
    if entry.as_bytes().get(1) == Some(&b':') {
        return false;
    }
    for seg in entry.split('/') {
        if seg == ".." || seg == "." {
            return false;
        }
    }
    !entry.contains('\\')
}

/// `true` when an entry list looks like a game-root archive (DefiladeSE):
/// the sentry DLL at the root or a `mods/DefiladeSE/` entry.
pub fn is_game_root_archive(entries: &[String]) -> bool {
    entries
        .iter()
        .any(|e| e == SENTRY_DLL || e.starts_with("mods/DefiladeSE/"))
}

/// First path segment of a zip entry, or "" for a root-level file.
pub fn top_segment(entry: &str) -> &str {
    match entry.find('/') {
        Some(at) => &entry[..at],
        None => "",
    }
}

/// Path inside a leading `mods/` folder: authors zip `mods/<mod>/` so that
/// players can extract it straight into the game folder.
fn inside_mods(entry: &str) -> Option<&str> {
    let top = top_segment(entry);
    top.eq_ignore_ascii_case("mods")
        .then(|| &entry[top.len() + 1..])
        .filter(|rest| !rest.is_empty())
}

/// Decide the install shape for an archive. Standard mods keep a single top
/// folder, or get one named after the mod when the archive is flat or holds
/// several mods (DefiladeSE also finds mods one folder deeper).
pub fn classify(entries: &[String], mod_name: &str) -> InstallKind {
    if is_game_root_archive(entries) {
        return InstallKind::GameRoot;
    }
    let mut inner: Vec<&str> = entries.iter().filter_map(|e| inside_mods(e)).collect();
    if inner.is_empty() {
        inner = entries.iter().map(String::as_str).collect();
    }
    let mut tops: Vec<&str> = Vec::new();
    for e in inner {
        let t = top_segment(e);
        if !t.is_empty() && !tops.contains(&t) {
            tops.push(t);
        }
    }
    if tops.len() == 1 && !tops[0].eq_ignore_ascii_case("mods") {
        return InstallKind::Standard {
            folder: tops[0].to_string(),
        };
    }
    InstallKind::Standard {
        folder: sanitize_folder(mod_name),
    }
}

/// Turn a display name into a safe single folder name.
pub fn sanitize_folder(name: &str) -> String {
    let mut out = String::new();
    for &b in name.as_bytes() {
        if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' {
            out.push(b as char);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() {
        out.push_str("Mod");
    }
    out
}

/// The destination directory for a standard install.
pub fn standard_dest(game_root: impl AsRef<Path>, folder: &str) -> PathBuf {
    game_root.as_ref().join("mods").join(folder)
}

/// Folders under `<game>/mods`, with the display name from `mod.json` when
/// the mod ships one, else the folder name. Sorted by folder.
pub fn list_installed(game_root: impl AsRef<Path>) -> Vec<(String, String)> {
    let Ok(listing) = fs::read_dir(game_root.as_ref().join("mods")) else {
        return Vec::new();
    };
    let mut out: Vec<(String, String)> = listing
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| {
            let folder = entry.file_name().to_string_lossy().into_owned();
            let name = fs::read_to_string(entry.path().join("mod.json"))
                .ok()
                .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
                .and_then(|json| Some(json.get("name")?.as_str()?.to_string()))
                .unwrap_or_else(|| folder.clone());
            (folder, name)
        })
        .collect();
    out.sort();
    out
}

/// The destination for a game-root entry: `<game>/<entry>`; the DLL is
/// handled specially by the caller before extraction.
pub fn game_root_dest(game_root: impl AsRef<Path>, entry: &str) -> PathBuf {
    game_root.as_ref().join(entry)
}

/// Backup the original sentry DLL if needed, then return the state the
/// caller should record. Never overwrites an existing `libsentry_orig.dll`.
pub fn ensure_dll_backup(game_root: impl AsRef<Path>) -> bool {
    let game = game_root.as_ref();
    let orig = game.join(SENTRY_ORIG);
    if orig.exists() {
        return true;
    }
    let dll = game.join(SENTRY_DLL);
    if !dll.exists() {
        return false;
    }
    fs::rename(dll, orig).is_ok()
}

/// What uninstalling a game-root install must do: restore the DLL when a
/// backup exists, remove the proxy and `mods/DefiladeSE` either way.
pub fn uninstall_game_root(game_root: impl AsRef<Path>) -> bool {
    let game = game_root.as_ref();
    let orig = game.join(SENTRY_ORIG);
    let dll = game.join(SENTRY_DLL);
    let folder = standard_dest(game, DEFILADE_SE_FOLDER);
    let _ = fs::remove_dir_all(folder);
    let _ = fs::remove_file(&dll);
    if orig.exists() {
        return fs::rename(orig, dll).is_ok();
    }
    false
}

/// Uninstall a standard mod by removing exactly its folder.
pub fn uninstall_standard(game_root: impl AsRef<Path>, folder: &str) -> bool {
    let dest = standard_dest(game_root, folder);
    fs::remove_dir_all(dest).is_ok()
}

/// Install a zip archive file. Standard archives extract under
/// `<game>/mods/<folder>`; game-root archives extract under `<game>`, with
/// the DLL backup rule applied first. Returns the install kind for the registry.
pub fn install_zip(
    game_root: impl AsRef<Path>,
    zip_path: impl AsRef<Path>,
    mod_name: &str,
) -> Result<InstallKind, InstallError> {
    let game = game_root.as_ref();
    let file = File::open(zip_path.as_ref()).map_err(|_| InstallError::Io {
        detail: "cannot read zip file".into(),
    })?;
    let mut archive = ZipArchive::new(file).map_err(|_| InstallError::BadArchive {
        detail: "zip parse failed".into(),
    })?;
    let mut entries: Vec<String> = Vec::with_capacity(archive.len());
    for index in 0..archive.len() {
        let entry = archive
            .by_index_raw(index)
            .and_then(|f| f.name().map(|n| n.into_owned()))
            .map_err(|_| InstallError::BadArchive {
                detail: "zip parse failed".into(),
            })?;
        entries.push(entry);
    }
    for e in &entries {
        if !safe_entry(e) {
            return Err(InstallError::UnsafePath { entry: e.clone() });
        }
    }
    let kind = classify(&entries, mod_name);
    match &kind {
        InstallKind::GameRoot => {
            ensure_dll_backup(game);
        }
        InstallKind::Standard { folder } => {
            let dest = standard_dest(game, folder);
            let _ = fs::remove_dir_all(&dest);
            fs::create_dir_all(&dest).map_err(|_| InstallError::Io {
                detail: "cannot create mod folder".into(),
            })?;
        }
    }
    for (index, entry) in entries.iter().enumerate() {
        if entry.ends_with('/') {
            continue;
        }
        let mut data = Vec::new();
        let bad = || InstallError::BadArchive {
            detail: "entry decode failed".into(),
        };
        let mut file = archive.by_index(index).map_err(|_| bad())?;
        file.read_to_end(&mut data).map_err(|_| bad())?;
        let target = match &kind {
            InstallKind::Standard { folder } => {
                let rel = strip_top(inside_mods(entry).unwrap_or(entry), folder);
                standard_dest(game, folder).join(rel)
            }
            InstallKind::GameRoot => {
                if entry == SENTRY_DLL {
                    game.join(SENTRY_DLL)
                } else {
                    game_root_dest(game, entry)
                }
            }
        };
        let parent = target.parent().ok_or_else(|| InstallError::BadLayout {
            detail: "entry has no parent".into(),
        })?;
        fs::create_dir_all(parent).map_err(|_| InstallError::Io {
            detail: "cannot create directories".into(),
        })?;
        fs::write(&target, &data).map_err(|_| InstallError::Io {
            detail: "cannot write entry".into(),
        })?;
    }
    Ok(kind)
}

pub fn strip_top(entry: &str, folder: &str) -> String {
    let prefix = format!("{folder}/");
    match entry.strip_prefix(&prefix) {
        Some(rest) => rest.to_string(),
        None => entry.to_string(),
    }
}

/// Install a bare `.pck` file into `<game>/mods/<folder>/` as its own folder.
pub fn install_pck(
    game_root: impl AsRef<Path>,
    pck_path: impl AsRef<Path>,
    mod_name: &str,
) -> Result<InstallKind, InstallError> {
    let pck = pck_path.as_ref();
    let folder = sanitize_folder(mod_name);
    let dest = standard_dest(game_root, &folder);
    fs::create_dir_all(&dest).map_err(|_| InstallError::Io {
        detail: "cannot create mod folder".into(),
    })?;
    let bytes = fs::read(pck).map_err(|_| InstallError::Io {
        detail: "cannot read pck file".into(),
    })?;
    let name = pck
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_else(|| "mod.pck".into());
    fs::write(dest.join(name), bytes).map_err(|_| InstallError::Io {
        detail: "cannot write pck file".into(),
    })?;
    Ok(InstallKind::Standard { folder })
}

/// Install from a downloaded file, dispatching on extension.
pub fn install_file(
    game_root: impl AsRef<Path>,
    file_path: impl AsRef<Path>,
    mod_name: &str,
) -> Result<InstallKind, InstallError> {
    let path = file_path.as_ref();
    let lower = path.to_string_lossy().to_ascii_lowercase();
    if lower.ends_with(".zip") {
        return install_zip(game_root, path, mod_name);
    }
    if lower.ends_with(".pck") {
        return install_pck(game_root, path, mod_name);
    }
    Err(InstallError::UnknownFormat {
        detail: path.to_string_lossy().into_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(prefix: &str) -> Self {
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let dir = std::env::temp_dir().join(format!("{prefix}-{}-{n}-{nanos}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn build_zip(path: &Path, entries: &[(&str, &[u8])]) {
        let file = File::create(path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options =
            zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        for (name, data) in entries {
            writer.start_file(*name, options).unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap();
    }

    #[test]
    fn safe_entry_rejects_traversal_and_absolute_paths() {
        assert!(!safe_entry("../evil.txt"));
        assert!(!safe_entry("a/../../evil.txt"));
        assert!(!safe_entry("/abs/path.txt"));
        assert!(!safe_entry("\\windows\\path.txt"));
        assert!(!safe_entry("C:/drive/file.txt"));
        assert!(!safe_entry("C:\\x"));
        assert!(!safe_entry("."));
        assert!(!safe_entry(""));
        assert!(safe_entry("MyMod/mod.json"));
        assert!(safe_entry("mods/DefiladeSE/core/x.lua"));
        assert!(safe_entry("libsentry.windows.release.x86_64.dll"));
    }

    #[test]
    fn classify_detects_game_root_archives() {
        assert_eq!(
            classify(
                &names(&[SENTRY_DLL, "mods/DefiladeSE/core/mod.json"]),
                "DefiladeSE"
            ),
            InstallKind::GameRoot
        );
        assert_eq!(
            classify(&names(&["mods/DefiladeSE/core/mod.json"]), "Other"),
            InstallKind::GameRoot
        );
        assert_eq!(
            classify(&names(&["MyMod/mod.json", "MyMod/main.gd"]), "MyMod"),
            InstallKind::Standard {
                folder: "MyMod".into()
            }
        );
        assert_eq!(
            classify(&names(&["mod.json", "main.gd"]), "Flat Mod"),
            InstallKind::Standard {
                folder: "Flat_Mod".into()
            }
        );
        assert_eq!(
            classify(&names(&["A/x", "B/y"]), "Two Tops!"),
            InstallKind::Standard {
                folder: "Two_Tops_".into()
            }
        );
    }

    #[test]
    fn sanitize_folder_makes_a_safe_single_name() {
        assert_eq!(sanitize_folder("Cool Mod!"), "Cool_Mod_");
        assert_eq!(sanitize_folder("My Mod!"), "My_Mod_");
        assert_eq!(sanitize_folder("DefiladeSE"), "DefiladeSE");
        assert_eq!(sanitize_folder(""), "Mod");
        assert_eq!(sanitize_folder("a/b\\c"), "a_b_c");
        assert_eq!(sanitize_folder("a-b_c9"), "a-b_c9");
    }

    #[test]
    fn strip_top_removes_the_top_folder() {
        assert_eq!(strip_top("MyMod/sub/file.txt", "MyMod"), "sub/file.txt");
        assert_eq!(strip_top("MyMod/mod.json", "MyMod"), "mod.json");
        assert_eq!(strip_top("other/file.txt", "MyMod"), "other/file.txt");
    }

    #[test]
    fn ensure_dll_backup_never_overwrites_existing_backup() {
        let td = TempDir::new("mm-dll");
        let game = td.path().join("game");
        fs::create_dir_all(&game).unwrap();
        fs::write(game.join(SENTRY_DLL), b"ORIGINAL").unwrap();
        assert!(ensure_dll_backup(&game));
        assert_eq!(fs::read(game.join(SENTRY_ORIG)).unwrap(), b"ORIGINAL");
        assert!(!game.join(SENTRY_DLL).exists());
        fs::write(game.join(SENTRY_DLL), b"PROXY2").unwrap();
        assert!(ensure_dll_backup(&game));
        assert_eq!(fs::read(game.join(SENTRY_ORIG)).unwrap(), b"ORIGINAL");
        assert_eq!(fs::read(game.join(SENTRY_DLL)).unwrap(), b"PROXY2");
    }

    #[test]
    fn ensure_dll_backup_returns_false_without_dll() {
        let td = TempDir::new("mm-dll-none");
        assert!(!ensure_dll_backup(td.path()));
    }

    #[test]
    fn install_zip_installs_a_standard_mod_under_mods_folder() {
        let td = TempDir::new("mm-install");
        let game = td.path().join("game");
        let zip_path = td.path().join("cool.zip");
        build_zip(
            &zip_path,
            &[
                ("CoolMod/mod.json", b"{\"name\":\"CoolMod\"}"),
                ("CoolMod/scripts/main.gd", b"extends Node"),
            ],
        );
        assert_eq!(
            install_zip(&game, &zip_path, "Cool Mod").unwrap(),
            InstallKind::Standard {
                folder: "CoolMod".into()
            }
        );
        let dest = game.join("mods").join("CoolMod");
        assert!(dest.is_dir());
        assert_eq!(
            fs::read_to_string(dest.join("mod.json")).unwrap(),
            "{\"name\":\"CoolMod\"}"
        );
        assert_eq!(
            fs::read_to_string(dest.join("scripts/main.gd")).unwrap(),
            "extends Node"
        );
    }

    #[test]
    fn install_zip_unwraps_a_mods_folder_and_keeps_other_mods() {
        let td = TempDir::new("mm-wrapped");
        let game = td.path().join("game");
        let zip_path = td.path().join("wrapped.zip");
        build_zip(&zip_path, &[("mods/gore/mod.json", b"{}"), ("README.md", b"r")]);
        let gore = InstallKind::Standard { folder: "gore".into() };
        assert_eq!(install_zip(&game, &zip_path, "Brutal Gore").unwrap(), gore);

        build_zip(&zip_path, &[("mods/a/mod.json", b"{}"), ("mods/b/mod.json", b"{}")]);
        let pack = InstallKind::Standard { folder: "Two_Mods".into() };
        assert_eq!(install_zip(&game, &zip_path, "Two Mods").unwrap(), pack);

        for file in ["gore/mod.json", "gore/README.md", "Two_Mods/a/mod.json", "Two_Mods/b/mod.json"] {
            assert!(game.join("mods").join(file).is_file(), "{file}");
        }
        assert!(!game.join("mods/mods").exists());
    }

    #[test]
    fn install_zip_refuses_traversal_entries() {
        let td = TempDir::new("mm-traversal");
        let game = td.path().join("game");
        let zip_path = td.path().join("evil.zip");
        build_zip(&zip_path, &[("../evil.txt", b"x")]);
        assert_eq!(
            install_zip(&game, &zip_path, "Evil"),
            Err(InstallError::UnsafePath {
                entry: "../evil.txt".into()
            })
        );
        assert!(!td.path().join("evil.txt").exists());
    }

    #[test]
    fn install_zip_game_root_backs_up_dll_and_extracts_at_game_root() {
        let td = TempDir::new("mm-se");
        let game = td.path().join("game");
        fs::create_dir_all(&game).unwrap();
        fs::write(game.join(SENTRY_DLL), b"ORIGINAL").unwrap();
        let zip_path = td.path().join("se.zip");
        build_zip(
            &zip_path,
            &[
                (SENTRY_DLL, b"PROXY"),
                ("mods/DefiladeSE/core/mod.json", b"{}"),
            ],
        );
        assert_eq!(
            install_zip(&game, &zip_path, "DefiladeSE").unwrap(),
            InstallKind::GameRoot
        );
        assert_eq!(fs::read(game.join(SENTRY_ORIG)).unwrap(), b"ORIGINAL");
        assert_eq!(fs::read(game.join(SENTRY_DLL)).unwrap(), b"PROXY");
        assert_eq!(
            fs::read(game.join("mods/DefiladeSE/core/mod.json")).unwrap(),
            b"{}"
        );

        assert!(uninstall_game_root(&game));
        assert_eq!(fs::read(game.join(SENTRY_DLL)).unwrap(), b"ORIGINAL");
        assert!(!game.join(SENTRY_ORIG).exists());
        assert!(!game.join("mods/DefiladeSE").exists());
    }

    #[test]
    fn install_pck_and_install_file_dispatch() {
        let td = TempDir::new("mm-pck");
        let game = td.path().join("game");
        let pck = td.path().join("MyMod.PCK");
        fs::write(&pck, b"pckbytes").unwrap();
        assert_eq!(
            install_file(&game, &pck, "My Mod").unwrap(),
            InstallKind::Standard {
                folder: "My_Mod".into()
            }
        );
        assert_eq!(
            fs::read(game.join("mods/My_Mod/MyMod.PCK")).unwrap(),
            b"pckbytes"
        );
        let other = td.path().join("readme.txt");
        fs::write(&other, b"x").unwrap();
        assert!(matches!(
            install_file(&game, &other, "X"),
            Err(InstallError::UnknownFormat { .. })
        ));
        assert!(uninstall_standard(&game, "My_Mod"));
        assert!(!game.join("mods/My_Mod").exists());
    }
}
