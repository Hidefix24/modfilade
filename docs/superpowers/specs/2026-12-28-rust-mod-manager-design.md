# Defilade Mod Manager — Rust version design

- Status: proposed
- Date: 2026-12-28
- Replaces: the Blood implementation in `defilade-manager/` (kept as a reference until the Rust version is verified in game)

## Intent

The Blood version works but looks poor: its `ui` toolkit has no real
visual depth (no gradients that matter, no native folder picker, no
icons). Rust + egui/eframe gives a native window with custom painting,
so the interface can finally look like Defilade's tactical HUD. The
product behavior is already decided (see `PRODUCT.md` and the ADRs);
this design only re-implements it in Rust, better organized.

## Goals

- Same behavior as the Blood version, verified in game (F9 / DefiladeSE).
- A real interface: two-column command console, animated tactical
  backdrop, gradients, shadows, icons, native folder picker.
- Modular, testable code: logic independent from the UI.
- Single self-contained `.exe` for Windows (no WebView, no runtime).

## Non-goals

- No new features beyond the Blood version (no profiles, no update
  checks, no dependency management, no Nexus collections).
- No change to Nexus behavior: same API chain, same 403 fallback
  (open page + auto-detect + manual import).
- No redistribution of DefiladeSE or any game file.

## Approaches considered

1. **egui / eframe (chosen).** Native window, immediate-mode painting,
   custom HUD drawing is a first-class use case. One crate builds one
   `.exe`. Trade-off: visual polish is hand-drawn, not declarative.
2. **Slint.** Declarative `.slint` UI, clean rendering, but steeper
   learning curve and a more specific build pipeline.
3. **Tauri + web.** The prettiest possible result (HTML/CSS/JS), but
   depends on a WebView, heavier distribution, less native.

## Architecture (workspace, two crates)

```
crates/
  dm-core/          # pure logic, no UI, fully unit-tested
    src/nexus.rs        # Nexus API v3 client (search, detail, files, versions, download-link)
    src/install.rs      # ZIP extraction, root-game branch, DLL backup, safety
    src/store.rs        # config + registry JSON next to the exe
    src/paths.rs        # Steam library detection (VDF), downloads default
    src/watch.rs        # snapshot/diff of the watch folder, stability rule
    src/launch.rs       # launch Defilade.exe / open folder / open URL
  dm-app/           # egui/eframe window only
    src/main.rs         # entry point
    src/app.rs          # state, async commands, debounce, watch polling
    src/theme.rs        # palette, fonts, spacing tokens
    src/widgets.rs      # HUD panels, buttons, fields, backdrop canvas
```

- `dm-core` never imports `egui`. `dm-app` calls `dm-core` functions and
  renders their results. Async network work runs on a worker thread and
  posts results back as events; the UI thread never blocks.
- The existing Blood modules map 1:1 (`nexus.blood` -> `nexus.rs`, etc.),
  so behavior ports directly and tests port with it.

## Behavior preserved (from the Blood version / ADRs)

- Personal Nexus API key, stored locally in plaintext next to the exe.
- Search (instant, from 3 letters, 350 ms debounce, last query wins).
- Files -> versions -> install; 403 => open Nexus page, watch folder
  auto-detect (snapshot first, ignore partial downloads, stable for two
  polls), manual import by path.
- DefiladeSE installed at game root (proxy DLL + `mods/DefiladeSE/`);
  original DLL preserved as `libsentry_orig.dll` and never overwritten.
- Uninstall restores the DLL; confirmation before overwriting an
  existing mod folder (the Rust version asks via a confirm dialog).
- Installed list scanned from `mods/`; launch button disabled while
  busy/watching.

## Visual direction (Operate mode, Defilade HUD)

- Near-black ground, hairline-bordered translucent panels, condensed
  uppercase labels, olive accent, amber warnings, red only for danger.
- Header bar with title + live state chip (READY / WORKING / WATCHING)
  and a slow tactical sweep; full-window animated backdrop (grid,
  sweep, corner ticks) painted on a custom `egui::painter` layer.
- Two columns: left = connection / search / files / versions;
  right = installed mods / status.
- Native folder picker (rfd) for game folder and watch folder.
- Result cards with fade-in; buttons with hover/pressed states.
- Tabular numerals for download counts and file sizes.

## Constraints

- Windows x86_64 only for v1.
- Defilade game id `11349`, domain `defilade`.
- All writes stay inside the game folder or the app's `data/` next to
  the exe. Never write to `~/.claude` or any protected path.
- Nexus API key is a secret: never printed, never committed, never
  logged. The existing key in `defilade-manager/data/` stays local.

## Verification

- `cargo test` for `dm-core` (install safety, path parsing, watch diff,
  config round-trip).
- `cargo clippy` clean on warnings introduced by the port.
- Manual background capture of the window; search a real mod.
- In-game check: install DefiladeSE, launch Defilade, press F9, confirm
  the DefiladeSE menu opens.

## What is left to the builder

- Exact crate names/versions for `reqwest`, `serde`, `zip`, `rfd`,
  `eframe` (pick current stable releases at build time).
- Whether the watch poll runs on a timer (2 s) or a filesystem watcher
  (polling is simpler and sufficient; default to polling).
