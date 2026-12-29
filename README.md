# Modfilade

A mod manager for Defilade. Browse, install and remove [Defilade](https://www.nexusmods.com/defilade) mods from one window.

![The mod catalogue](docs/images/catalogue.png)

## What it does

- Lists every Defilade mod on Nexus Mods. Sort by downloads, likes, size or last update.
- Installs mods in the right folder, including DefiladeSE, which most mods need.
- Picks up the file you download in your browser and installs it by itself.
- Turns mods on and off, and shows which ones have an update.
- Saves mod lists, and shares them as text.
- Copies your saves before each game started from the app.
- Removes mods, and restores the original game file when you remove DefiladeSE.
- Finds the game in your Steam libraries on first launch.

## Install

1. Download `Modfilade.zip` from the [latest release](../../releases/latest).
2. Extract it to a folder of its own, for example in Documents.
3. Run `Modfilade.exe` and follow the setup page.

You need 64-bit Windows, Defilade on Steam, and a Nexus Mods account to download mods.
The program is not signed, so Windows may show a warning the first time.

To uninstall, remove your mods from the Installed tab, then delete the folder.

## Nexus API key

Optional, and only useful with Nexus Premium: mods then download without the browser.
The key is stored in plain text in the `data` folder next to the program and is only sent to Nexus Mods.
Never share that folder.

## Known limits

- Early version. Installing DefiladeSE on a PC that never had it still needs wider testing.
- Updates are only detected for mods installed with Modfilade.
- It does not check whether a mod is safe.
- It installs `.zip` and `.pck` files only.

## Build

With [Rust](https://rustup.rs) and Git Bash on Windows:

```
cd rust
cargo test --workspace
sh package.sh
```

The zip appears in `rust/dist`. `defilade-manager/` is the first version, kept for reference.

## Credits

- Made by Hidefix24, with Claude (Anthropic) writing the code.
- DefiladeSE by P3LAY. Mod names, pictures and numbers come from Nexus Mods and belong to their authors.
- Barlow fonts, under the SIL Open Font License.
- The banner uses the artwork Steam already keeps on your PC. No game file is included.

Unofficial fan tool, not affiliated with the makers of Defilade, Valve or Nexus Mods.
