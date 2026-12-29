//! Launch the game and open folders/URLs in the OS shell.

use std::path::Path;
use std::process::Command;

/// Spawn `Defilade.exe` with cwd = `game_root`, detached.
pub fn launch_game(game_root: &str) -> Result<(), String> {
    let exe = Path::new(game_root).join("Defilade.exe");
    let mut cmd = Command::new(&exe);
    cmd.current_dir(game_root);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // DETACHED_PROCESS: do not attach the game to the manager's console.
        cmd.creation_flags(0x0000_0008);
    }
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("Failed to launch {}: {e}", exe.display()))
}

/// Windows refuses to open a program for writing while it runs.
pub fn is_running(exe: &Path) -> bool {
    const SHARING_VIOLATION: i32 = 32;
    std::fs::OpenOptions::new()
        .write(true)
        .open(exe)
        .is_err_and(|err| err.raw_os_error() == Some(SHARING_VIOLATION))
}

/// Open a folder in Explorer (background: no window is focused).
pub fn open_folder(path: &str) {
    start(path);
}

/// Open a URL in the default browser (background: no window is focused).
pub fn open_url(url: &str) {
    start(url);
}

#[cfg(windows)]
fn start(target: &str) {
    let _ = Command::new("cmd")
        .args(["/c", "start", "", target])
        .spawn();
}

#[cfg(not(windows))]
fn start(_target: &str) {}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn a_running_program_is_noticed() {
        assert!(is_running(&std::env::current_exe().unwrap()));
        let idle = std::env::temp_dir().join(format!("dm-idle-{}.exe", std::process::id()));
        std::fs::write(&idle, b"").unwrap();
        assert!(!is_running(&idle));
        std::fs::remove_file(&idle).unwrap();
        assert!(!is_running(&idle));
    }
}
