# Defilade Mod Manager (Rust) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]]`) syntax for tracking.

**Goal:** Re-implement the Defilade mod manager in Rust with egui, keeping the Blood version's verified behavior (Nexus search, install, watch-folder auto-detect, DefiladeSE root install, F9 verified in game) in a two-crate workspace.

**Architecture:** `dm-core` holds all logic (Nexus API, installer, store, paths, watch, launch) with no UI dependency and unit tests. `dm-app` is the egui window: state + async commands + theme/widgets. Async network work runs on a worker thread and posts results back as events.

**Tech Stack:** Rust (stable), `eframe`/`egui`, `reqwest` (blocking, rustls), `serde`/`serde_json`, `zip`, `rfd` (native folder picker), `dirs`.

**Spec:** `docs/superpowers/specs/2026-12-28-rust-mod-manager-design.md`

## Global Constraints

- Windows x86_64 only for v1.
- Defilade game id `11349`, domain `defilade`.
- Personal Nexus API key only; stored locally in plaintext in `data/` next to the exe; never printed, logged, or committed.
- All writes stay inside the game folder or the app's `data/` next to the exe.
- Behavior preserved from the Blood version: search from 3 letters, 350 ms debounce, last query wins; files -> versions -> install; 403 => open Nexus page + watch auto-detect + manual import; DefiladeSE at game root with DLL backup; confirm before overwriting an existing mod folder; installed list scanned from `mods/`; launch disabled while busy/watching.
- The Blood version in `defilade-manager/` stays intact until the Rust version is verified in game.

## Review Focus

- `download-link` returns 403 for free accounts: the app must open the Nexus page and start watching, never report a hard failure. Pinned by Task 3 tests (status mapping) and Task 6 behavior.
- Zip entries with `..`, absolute paths, or drive letters must never be written outside the destination. Pinned by Task 2 tests.
- Installing DefiladeSE must never overwrite an existing `libsentry_orig.dll` (author's recursion crash). Pinned by Task 2 tests.
- A `.crdownload`/`.part` file, or a file still growing, must never be auto-installed. Pinned by Task 4 tests.
- A file already present in the watch folder before clicking must never be picked up. Pinned by Task 4 tests (snapshot-first rule).
- Nexus API responses use string ids and nested `author`/`category`; decoding must tolerate unknown fields. Pinned by Task 3 tests.

---

### Task 1: Workspace scaffold + paths + store

**Files:**
- Create: `rust/Cargo.toml` (workspace)
- Create: `rust/crates/dm-core/Cargo.toml`
- Create: `rust/crates/dm-core/src/lib.rs`
- Create: `rust/crates/dm-core/src/paths.rs`
- Create: `rust/crates/dm-core/src/store.rs`
- Create: `rust/crates/dm-app/Cargo.toml`
- Create: `rust/crates/dm-app/src/main.rs` (placeholder window)

**Interfaces:**
- Produces: `dm_core::paths::{GAME_DOMAIN, GAME_ID, is_game_root, parse_vdf_path, steam_libraries, discover_game_roots}`
- Produces: `dm_core::store::{Config, RegistryEntry, Registry, data_dir, load_config, save_config, load_registry, save_registry, upsert, remove_entry, find_entry, defiladese_installed}`
- Produces: `dm_app` binary that opens an empty egui window (verifies the toolchain end-to-end).

- [ ] **Step 1: Write failing tests** in `paths.rs` and `store.rs`: VDF path parsing (`"path"  "D:\\Games\\Steam"`, missing quote => None, empty => None), `steam_libraries` on a fixture VDF string, `upsert` replaces by id, `remove_entry`/`find_entry` round-trip, `defiladese_installed` true only for mod 3. Run `cargo test -p dm-core` — expect compile failure (modules missing).
- [ ] **Step 2: Implement** `paths.rs` and `store.rs` ported from the Blood sources (see spec). `data_dir()` = parent of `std::env::current_exe()` + `data`, fallback `"data"`. Config/registry JSON with `serde` defaults (missing file => empty struct).
- [ ] **Step 3: Scaffold** `dm-app` with `eframe` and a placeholder `App` that only draws the window title; `cargo build` must succeed.
- [ ] **Step 4: Run** `cargo test -p dm-core && cargo build` — expect all tests pass.
- [ ] **Step 5: Commit** `git add rust && git commit -m "feat(rust): workspace scaffold, paths and store"`.

### Task 2: Installer (install.rs)

**Files:**
- Create: `rust/crates/dm-core/src/install.rs`

**Interfaces:**
- Produces: `dm_core::install::{InstallKind, InstallError, safe_entry, is_game_root_archive, classify, sanitize_folder, ensure_dll_backup, uninstall_game_root, uninstall_standard, install_zip, install_pck, install_file, describe_install}`

- [ ] **Step 1: Write failing tests**: `safe_entry` rejects `../x`, `/abs`, `C:\x`, `.`, empty; accepts `mods/DefiladeSE/core/x.lua`. `classify` returns GameRoot for the sentry DLL or `mods/DefiladeSE/` entries, Standard with single top folder otherwise, sanitized mod name when flat/multiple tops. `sanitize_folder` maps `My Mod!` to `My_Mod_`. `ensure_dll_backup` renames the DLL once and never overwrites an existing backup (temp dir fixture).
- [ ] **Step 2: Implement** ported from `install.blood`: extraction with `zip` crate, entry safety check before any write, standard dest `<game>/mods/<folder>`, game-root dest `<game>/<entry>`, DLL backup rule, uninstall restores the backup.
- [ ] **Step 3: Run** `cargo test -p dm-core install` — expect pass.
- [ ] **Step 4: Commit** `git add rust && git commit -m "feat(rust): installer with root-game branch and DLL backup"`.

### Task 3: Nexus client (nexus.rs + types)

**Files:**
- Create: `rust/crates/dm-core/src/nexus.rs`

**Interfaces:**
- Produces: `dm_core::nexus::{SearchMod, ModDetailData, ModFileVersion, NexusError, describe_nexus, search, mod_detail, file_versions, download_link, download_to_file}`

- [ ] **Step 1: Write failing tests**: JSON decode of a search response (string ids, nested author/category, unknown fields ignored), a mod detail response, a versions response, a download-links response; `describe_nexus` maps 403 to a message mentioning the website download key.
- [ ] **Step 2: Implement** ported from `nexus.blood`/`nexus_types.blood` using `reqwest` blocking client with `apikey` header; search `POST /mods/search` with only `{"query": ...}`; `download_to_file` streams chunks and removes the partial file on failure; `NexusError::Http` carries status.
- [ ] **Step 3: Run** `cargo test -p dm-core nexus` — expect pass.
- [ ] **Step 4: Commit** `git add rust && git commit -m "feat(rust): Nexus API client"`.

### Task 4: Watch folder + launch helpers

**Files:**
- Create: `rust/crates/dm-core/src/watch.rs`
- Create: `rust/crates/dm-core/src/launch.rs`

**Interfaces:**
- Produces: `dm_core::watch::{WatchFile, snapshot, watch_folder, is_installable, is_partial, new_installable, stable}`
- Produces: `dm_core::launch::{launch_game, open_folder, open_url}` (Windows `cmd /c start`)

- [ ] **Step 1: Write failing tests** ported from `watch.blood`: only new files returned; `.crdownload`/`.part`/non-zip ignored; `stable` requires identical size and mtime.
- [ ] **Step 2: Implement** both modules; `watch_folder` falls back to `dirs::home_dir()/Downloads`.
- [ ] **Step 3: Run** `cargo test -p dm-core watch` — expect pass.
- [ ] **Step 4: Commit** `git add rust && git commit -m "feat(rust): watch-folder auto-detect and launch helpers"`.

### Task 5: UI — theme, widgets, app state

**Files:**
- Create: `rust/crates/dm-app/src/theme.rs`
- Create: `rust/crates/dm-app/src/widgets.rs`
- Create: `rust/crates/dm-app/src/app.rs`
- Modify: `rust/crates/dm-app/src/main.rs`

**Interfaces:**
- Consumes: all `dm_core` APIs above.
- Produces: `dm_app::app::App` with `eframe::App` impl; state fields mirror the Blood version (api_key, game_root, watch_folder, search, results, files, versions, installed, selected mod, status, busy, watching, watch baseline/prev).

- [ ] **Step 1: Implement `theme.rs`**: Defilade palette (near-black, olive, amber, red), spacing tokens, fonts (tabular digits where available), panel/button/field styles.
- [ ] **Step 2: Implement `widgets.rs`**: HUD panel helper, primary/neutral button helpers, header with animated sweep canvas, full-window backdrop (grid + sweep + corner ticks) behind content.
- [ ] **Step 3: Implement `app.rs`**: header (title, state chip, LAUNCH), left column (connection fields + BROWSE buttons via `rfd` folder picker, search, results, files, versions), right column (installed, status, watching hint); worker-thread commands for search/detail/versions/install with events back; 350 ms debounce, generation counter; watch polling every 2 s (max 60 attempts) with snapshot-first rule; confirm dialog before overwriting an existing mod folder; launch disabled while busy/watching.
- [ ] **Step 4: Run** `cargo build` — expect success.
- [ ] **Step 5: Commit** `git add rust && git commit -m "feat(rust): egui command-console UI"`.

### Task 6: Verify in the real game

**Files:**
- Modify: none (verification only, plus notes in `MODLOG.md` if present).

- [ ] **Step 1: Run** `cargo test`, `cargo clippy` (fix only warnings introduced by the port), `cargo build --release`.
- [ ] **Step 2: Launch** the built exe in the background, capture the window without foregrounding; search a real mod ("DefiladeSE") and confirm results render.
- [ ] **Step 3: Install DefiladeSE** via the watch/auto-detect or manual import path; confirm `mods/DefiladeSE/` and `libsentry_orig.dll` exist.
- [ ] **Step 4: Launch Defilade, press F9**, confirm the DefiladeSE menu opens. Record evidence (screenshot + file listing).
- [ ] **Step 5: Commit** any fixes found during verification.
