# Product

<!-- impeccable:product-schema 1 -->

## Platform

desktop

## Stack

delegated: Blood 0.0.25 (`ui` + `ui.app`, `pkg/http`, `pkg/zip`) — chosen by the user as an explicit challenge; the existing design doc records the feasibility probes (live Nexus call, ZIP round-trip, window build all verified on this machine). No web stack, no Python fallback.

## Users

- **Primary: other Defilade players** (not just the author). They are not expected to have programming tools, to know folder layouts, or to ask the author for help. The tool must be simple enough to use alone.
- The author is also a user, but the design targets a player who downloads it once and runs it on their own Windows PC.

## Product Purpose

A desktop mod manager for Defilade that talks directly to the Nexus Mods API (v3), so a player can search Defilade mods, download them, and install them into the right place without manual folder juggling. Success means: a mod installed through the manager is visibly working in the game (e.g. DefiladeSE installed and its F9 menu appearing). The author has set this as the completion bar.

## Positioning

Defilade has no official mod manager, and the existing "Defilade Mod Management" mod (Nexus #208) works inside the game rather than managing downloads. This tool is the missing outside-the-game step: Nexus search, download and install, in one window, for a game whose modding is otherwise manual.

## Operating Context

- Windows 11 desktop app; Defilade installed via Steam (`...steamapps/common/Defilade`), with `Defilade.exe` as the marker file.
- Mods live in a `mods/` folder next to `Defilade.exe`. Most mods require DefiladeSE (Nexus mod #3) first; it replaces `libsentry.windows.release.x86_64.dll` at the game root and adds the F9 in-game menu.
- The Nexus API is experimental. Free Nexus accounts often get a 403 on download-link issuance without a website-generated download key; the tool must fall back to opening the mod page in the browser and importing the manually downloaded file.
- Each player uses their own personal Nexus API key, entered in the UI and stored only on their own machine.

## Capabilities and Constraints

Confirmed for v1:

- Search Defilade mods on Nexus (`POST /mods/search`).
- Browse a mod's files (`GET /mods/{id}/files`), then versions (`GET /mod-files/{id}/versions`), then download via `GET /games/defilade/mod-file-versions/{game_scoped_id}/download-link` using the version's `game_scoped_id`.
- Install two shapes: standard mods into `<game>/mods/<folder>`; game-root archives (DefiladeSE) extracted directly under `<game>`, with the original DLL backed up to `libsentry_orig.dll` only if it does not already exist, and never overwritten by the proxy.
- Uninstall restores exactly what was recorded, including the DLL restore for DefiladeSE (or a pointer to Steam's file-integrity check when no backup exists).
- Import a `.zip`/`.pck` downloaded by hand.
- List installed mods, launch Defilade, detect the game folder from Steam libraries or manual entry.

Explicitly out of scope for v1 (undecided, not denied): update checking, enable/disable profiles, dependency resolution, collections, multi-game support, endorsements. No bypass of Nexus's download-key requirement.

## Brand Commitments

None yet. No name, logo, colors, or voice has been committed. The design doc uses the working name "Defilade Mod Manager".

## Evidence on Hand

- `docs/superpowers/specs/2026-12-27-defilade-mod-manager-design.md` — corrected technical design (root-game install branch, DLL backup rule, versions chain).
- Verified probes on this machine: live `GET /games/defilade/trending-mods` returned 5 mods; `pkg/zip` round-trip passed; a minimal `ui.app` window builds and runs.
- `defilade-manager/` scaffold exists (`package.blood`, `package.lock`, `src/main.blood`, `src/paths.blood` — the latter not yet passing `blood check`).
- No screenshots, recordings, or testimonials yet.

## Product Principles

1. **Working in the game is the bar.** A download that lands in the wrong folder is a failure, not a partial success.
2. **One window, no setup ritual.** A player with only the tool and a Nexus account should reach an installed mod without asking for help.
3. **Never destroy game files silently.** The original DLL is backed up once and never overwritten; uninstall restores what was changed.
4. **Honest fallbacks.** When Nexus refuses an automatic download, say so and offer the manual import path instead of pretending it worked.
5. **The key stays on the player's PC.** No shared or embedded API key.

## Accessibility & Inclusion

No standard has been set yet. Ongoing work should keep text legible at window sizes and avoid color-only status signals; record a concrete standard if the user asks for one.
