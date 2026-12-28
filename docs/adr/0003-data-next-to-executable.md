# Manager data lives next to the executable

The manager stores its config (API key, game path), the install registry, and temporary downloads next to its own executable, in a `data/` folder beside it. The game folder is never used for manager files.

Considered Options:

- `%APPDATA%\DefiladeModManager\` — the Windows convention; survives a game reinstall and keeps the executable folder clean.
- Inside the game folder — puts manager files where the game itself lives, risking interference with game updates and file-integrity checks.

Consequences:

- The data folder travels with the executable, so the manager must be run from a writable location.
- The game folder stays clean: only mod files and the DefiladeSE DLL ever land there.
