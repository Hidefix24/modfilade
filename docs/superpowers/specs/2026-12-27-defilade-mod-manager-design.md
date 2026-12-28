# Defilade Mod Manager — Design

Date: 2026-12-27
Status: proposed (not yet approved — user said "ok fonce" to build; decisions settled by grill-with-docs rounds 2026-12-28, recorded in docs/adr/0001-0005)

## Intent

A desktop mod manager for Defilade that talks directly to the Nexus Mods API
(v3, `https://api.nexusmods.com/v3`), so a player can search Defilade mods,
download them, and install them into the right place — no manual folder
juggling. Each player uses their own Nexus personal API key; the key never
leaves the player's own machine.

## Why this is needed

- Defilade has no official mod manager. Installation is manual: drop a
  folder into `mods/` next to `Defilade.exe` (Steam install:
  `C:\Program Files (x86)\Steam\steamapps\common\Defilade\`).
- Most mods require **DefiladeSE** (Nexus mod #3) first; it replaces
  `libsentry.windows.release.x86_64.dll` and provides the F9 in-game menu.
  The manager assumes every mod requires it: before installing, it checks
  whether DefiladeSE is already present and installs it first if not (ADR 0001).
- Nexus Mods has ~160–200 Defilade mods (game domain `defilade`, game id 11349).

## Goals (v1)

- Window app (Blood `ui` + `ui.app`), single window.
- Search Defilade mods on Nexus live (`POST /mods/search`, `games: ["defilade"]`): fires at 3+ characters with a debounce pause; the most recent request wins (ADR 0005).
- List the files of a mod via `GET /mods/{id}/files`, then the downloadable
  versions of each file via `GET /mod-files/{id}/versions`, pick one, and
  download it via the API (`GET /games/defilade/mod-file-versions/{game_scoped_id}/download-link`)
  using the **version's** `game_scoped_id` (never the mod id or file id).
- Install rule depends on the archive shape (see Constraints): most mods go
  into `<game>\mods\<mod folder>`; archives that carry a game-root file
  (DefiladeSE) are extracted under `<game>` instead.
- Import a `.zip`/`.pck` already downloaded by hand (Nexus free-user
  download-key fallback), installing it the same way.
- List installed mods by scanning `<game>\mods\` (hand-placed folders
  included), uninstall them, and launch Defilade. The install registry is
  kept for uninstall metadata, but the list itself is a directory scan.
- A download failure leaves nothing half-installed: the partial file is
  discarded and a plain message is shown; the player can retry. Launching
  the game is disabled while a download/install is in progress.
- Per-player Nexus API key, entered in the UI and stored only in a local
  config file under the manager's data folder. No shared key. The key is
  stored in plain text (ADR 0004); the data folder sits next to the
  executable (ADR 0003).

## Non-goals (v1)

- No update checking, no enable/disable profiles, no dependency resolution,
  no collections, no Steam Workshop, no multi-game support, no endorsements.
- No bypass of Nexus's download-key requirement: when Nexus answers 403
  (free account without a website-generated download key), the UI says so,
  offers to open the mod page in the browser, and lets the player import the
  file they download there.

## Constraints (verified, 2026-12-27)

- Language: **Blood 0.0.25** (anomalyco/blood), installed under
  `%LOCALAPPDATA%\Programs\Blood\0.0.25`. Pre-alpha; Windows is experimental.
  Proved end-to-end on this machine: `http.Client.Host` fetched
  `GET /games/defilade/trending-mods` and printed 5 mods; `zip.Archive`
  round-trips a `.zip`; a minimal `ui.app` window builds and runs.
- Toolchain present: Clang 23.1.4 + `lld-link`, VS Build Tools 2022
  (MSVC 14.44). `blood build` needs no extra setup.
- Nexus API is `Experimental` (per OpenAPI) and TLS in `pkg/http`/`pkg/tls`
  is unaudited — acceptable for a personal tool, disclosed in the README.
- API auth: header `apikey: <key>`. Search works without a key; download-link
  issuance needs a key and, for free accounts, a `key`+`expires` pair the
  website generates — hence the import fallback above.
- Mod archives are ZIPs (`.zip`) or bare `.pck` files. ZIP extraction uses
  `pkg/zip` (`Archive.from_bytes`, `entries()`, `bytes_at()`); ZIP64,
  data descriptors, CRC checks are handled by the library. Extraction must
  refuse path traversal (`../`, absolute paths, drive letters) before writing.
- `.pck` files are not archives: they are copied as-is into `mods/`.
- Two install shapes, decided from the archive's entry list before writing:
  1. **Standard mod** — entries under a single top folder (e.g.
     `MyMod/mod.json`) keep that folder; a flat archive (`mod.json` /
     `main.gd` at the root) is placed under a folder named after the mod.
     Target: `<game>\mods\<folder>`.
  2. **Game-root archive** (DefiladeSE, Nexus mod #3) — detected by the
     presence of `libsentry.windows.release.x86_64.dll` at the archive root
     or a `mods/DefiladeSE/` entry. Its contents are extracted **directly
     under `<game>`** (DLL + `mods/DefiladeSE/core|ui`), never nested into
     `mods/<folder>`. This is the author's install layout; a generic
     `mod.json`-based rule would produce the wrong tree.
- **DLL safety (DefiladeSE).** Before overwriting
  `libsentry.windows.release.x86_64.dll`, rename the existing one to
  `libsentry_orig.dll` — **only if `libsentry_orig.dll` does not already
  exist**. Never overwrite `libsentry_orig.dll` with the proxy DLL (the
  author reports a recursion crash). If a backup already exists, leave it
  untouched and just replace the proxy.
- **Uninstalling DefiladeSE** removes `mods\DefiladeSE` *and* restores the
  original DLL: delete the proxy `libsentry.windows.release.x86_64.dll` and
  rename `libsentry_orig.dll` back (if present); if there is no backup, the
  UI says to run Steam's "Verify integrity of game files" instead of
  pretending the uninstall is clean. Ordinary mods uninstall by removing
  exactly their recorded folder.

## Approaches considered

1. **Blood `ui` + `ui.app`, `pkg/http` + `pkg/zip` (chosen).** Native window,
   real HTTPS, verified ZIP handling. Cost: pre-alpha language, effects/caps
   ceremony, `provide` wiring. Proven feasible by the probes above.
2. **Python + Tkinter.** Fastest to write, but Python is not guaranteed on
   other players' machines and the user explicitly asked for Blood.
3. **Reuse Vortex / the existing "Defilade Mod Management" mod (#208).**
   Vortex is generic and heavy; #208 is an in-game mod, not a download
   manager. Neither satisfies "download and manage from Nexus via the API".

## Architecture

Single Blood package `defilade-mod-manager`, one entry `manager.main`.

```
src/
  main.blood          entry: provide { std.sys.Host, http.Client.Host, ui.WindowHost }
                      then ui.app.run; state + draw + on handlers
  nexus.blood         Nexus API client (search, mod files, download link)
  nexus_types.blood   @derive(std.Json) response types (search, files, versions, links)
  install.blood       ZIP/.pck extraction + safe path checks + backup of game files
  store.blood         local config + installed-mod registry (JSON in data dir)
  paths.blood         game-folder discovery (Steam library scan + manual override)
  ui_state.blood      (folded into main.blood if small)
```

Design notes:

- HTTP calls happen in the `on` handler (message-driven UI). `http.Client`
  is `shareable`, so calls from the UI loop are fine; the handler sets a
  "busy" flag and the result arrives as a follow-up message via
  `ui.Cmds.after` / a second `provide` scope — if that proves awkward, do the
  work synchronously in the handler (simpler, blocks the window briefly).
  Decision made during implementation, recorded in the plan.
- `Msg` enum: `Search(text)`, `SearchDone(results)`, `SelectMod(id)`,
  `FilesLoaded(files)`, `Download(file_version_id)`, `DownloadDone(path)`,
  `Import(path)`, `Uninstall(id)`, `SetApiKey`, `SetGamePath`, `OpenModPage`,
  `LaunchGame`, `Refresh`.
- State holds: `api_key: str`, `game_root: str`, `query: str`,
  `results: Vec<SearchResult>`, `selected: Option<ModDetail>`,
  `files: Vec<ModFileVersion>`, `installed: Vec<InstalledMod>`,
  `status: str`, `busy: bool`.
- The API key is read/written only through `store.blood`; never logged.
- File listing chain: `GET /mods/{id}/files` returns mod *files* (update
  groups); `GET /mod-files/{id}/versions` returns their *versions*. The UI
  shows files, then versions of the chosen file. Download uses the
  version's `game_scoped_id` in `download-link`.
- Download: request signed links, take `links[0].url`, download the body
  with `http.Client` (`Client.open` + `read_body` + `close_body`) into a
  temp file in the data dir, then `install.blood` extracts it. Buffered
  `Client.execute` is not used for downloads (archives can exceed the
  default 8 MiB cap).
- Install applies the two shapes above. Game-root archives go under
  `<game>` with the DLL backup rule; standard mods go under
  `<game>\mods\<folder>`.
- Uninstall removes exactly what the registry records (folder, or the
  DefiladeSE game-root set with DLL restore). The registry entry stores
  the install kind and the list of paths it created.
- Game folder discovery: scan `steamapps\common\Defilade` under each Steam
  library found from `steamapps\libraryfolders.vdf` (fallback: default
  `C:\Program Files (x86)\Steam\steamapps\common\Defilade`). If not found,
  the player picks the folder manually in the UI; validation requires
  `Defilade.exe` to be present.

## Testing

- Unit tests (`*_tests.blood`) with `http.Client.Stub` for search parsing,
  download-link selection, and install path-safety (traversal rejection,
  `.pck` copy, top-folder detection).
- Live smoke: `blood run` with a real key configured by the user, download
  DefiladeSE, confirm `mods\DefiladeSE` appears and the game launches.
- Finish gate: `blood check`, `blood lint`, `blood test`, `blood build`.

## Risks

- Blood 0.0.25 is pre-alpha; the UI/network APIs may change between releases.
  Pin `toolchain` in `workspace.blood`/`package.blood` if needed.
- Nexus v3 endpoints are experimental; `download-link` behaviour for free
  accounts (403 without website key) is the main unknown — the import
  fallback covers it.
- `pkg/http` TLS is unaudited (per the package README). The manager only
  talks to `api.nexusmods.com` and Nexus CDN URLs; disclose in README.
