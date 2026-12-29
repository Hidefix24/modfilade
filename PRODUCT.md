# Product

<!-- impeccable:product-schema 1 -->

## Platform

desktop

## Stack

Rust, in `rust/`: `dm-core` (Nexus, install, storage; no UI) and `dm-app` (egui/eframe window, DirectX 12 with OpenGL fallback). One self-contained Windows `.exe`, no web view. The first version, written in Blood (`defilade-manager/`), is kept only as a reference.

## Users

- **Primary: other Defilade players** (not just the author). They are not expected to have programming tools, to know folder layouts, or to ask the author for help. The tool must be simple enough to use alone.
- The author is also a user, but the design targets a player who downloads it once and runs it on their own Windows PC.

## Product Purpose

A desktop mod manager for Defilade that talks directly to Nexus Mods, so a player can search Defilade mods, download them, and install them into the right place without manual folder juggling. Success means: a mod installed through the manager is visibly working in the game (e.g. DefiladeSE installed and its F9 menu appearing). The author has set this as the completion bar.

## Positioning

Defilade has no official mod manager, and "Defilade Mod Management" (Nexus #208) is a complete desktop manager, but its page describes adding files downloaded from the website. Modfilade is the simpler one: Nexus catalogue, download and install in one window.

## Operating Context

- Windows 11 desktop app; Defilade installed via Steam (`...steamapps/common/Defilade`), with `Defilade.exe` as the marker file.
- Mods live in a `mods/` folder next to `Defilade.exe`. Most mods require DefiladeSE (Nexus mod #3) first; it replaces `libsentry.windows.release.x86_64.dll` at the game root and adds the F9 in-game menu.
- Nexus only gives direct download links to Premium accounts, or with a temporary key created by the website's "Mod Manager Download" button (verified 2026-12-28: 403, "Download links require Premium, or a valid key and expires"; a Supporter account is not enough). Without Premium, the tool opens the file's page in the browser, watches the downloads folder and installs the file when it arrives.
- The catalogue, search and pictures need no key. A personal Nexus API key is optional, only useful with Premium, masked in the UI and stored only on the player's machine.

## Capabilities and Constraints

Confirmed for v1:

- Browse every Defilade mod with its picture, from the public Nexus GraphQL API (v2, 80 mods per page). Search, categories and sorting run locally and only ever show Defilade mods. The last list is kept for when Nexus is unreachable.
- Open a mod's sheet and install its main file, or any other current file. Download goes through `GET /v3/games/defilade/mod-file-versions/{file_id}/download-link`, with the browser fallback above.
- Install two shapes: standard mods into `<game>/mods/<folder>`; game-root archives (DefiladeSE) extracted directly under `<game>`, with the original DLL backed up to `libsentry_orig.dll` only if it does not already exist, and never overwritten by the proxy.
- Uninstall restores exactly what was recorded, including the DLL restore for DefiladeSE (or a pointer to Steam's file-integrity check when no backup exists).
- Install a `.zip`/`.pck` already on the PC.
- First launch: one setup page checks the game folder, DefiladeSE, the downloads folder and the optional key.
- List installed mods, launch Defilade, detect the game folder from Steam libraries or manual entry.

Added on 2026-12-29: on/off switches, updates, save backups, shared lists (see `docs/superpowers/specs/`).

Explicitly out of scope for v1 (undecided, not denied): dependency resolution, collections, multi-game support, endorsements. No bypass of Nexus's download-key requirement.

## Brand Commitments

- Name: "Modfilade", chosen by the user. Shown on Nexus as "Modfilade - Defilade Mod Manager".
- The look follows the game itself, at the user's request: the snowy battlefield key art with the vehicle lettering as an animated banner, then the game's HUD (warm black plates, sand gold for what is active, clipped top-right corners, white tab underline, diamond markers). Colours live in `theme.rs`; type is Barlow (OFL, bundled).
- The key art and logo are read from the player's own Steam cache; no game art ships with the tool.
- Rejected: the generic dark "radar and grid" look of the earlier versions.

## Evidence on Hand

- Automated tests (`cargo test --workspace`, 42 passing on 2026-12-29) cover archive safety, DLL backup, catalogue decoding, and a simulated browser download that is detected, installed and uninstalled.
- Live checks on 2026-12-28: 293 mods loaded with pictures; the 403 rule above.
- Not verified yet: a real mod installed from Nexus with the Rust version, then seen working in the game.
- `docs/superpowers/specs/` holds the original technical designs. Their visual direction is superseded by this file.

## Product Principles

1. **Working in the game is the bar.** A download that lands in the wrong folder is a failure, not a partial success.
2. **One window, no setup ritual.** A player with only the tool and a Nexus account should reach an installed mod without asking for help.
3. **Never destroy game files silently.** The original DLL is backed up once and never overwritten; uninstall restores what was changed.
4. **Honest fallbacks.** When Nexus refuses an automatic download, say so and offer the manual import path instead of pretending it worked.
5. **The key stays on the player's PC.** No shared or embedded API key.

## Accessibility & Inclusion

No standard has been set yet. Ongoing work should keep text legible at window sizes and avoid color-only status signals. Keyboard focus is visible, and the animated banner can be turned off in Settings; record a concrete standard if the user asks for one.
