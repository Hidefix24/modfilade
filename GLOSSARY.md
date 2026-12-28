# Defilade Mod Manager

A desktop mod manager for Defilade (Nexus Mods API v3) that searches, downloads and installs mods into the game folder, for other Defilade players.

## Language

**Mod**:
A downloadable package from Nexus Mods for Defilade, installed into the game.
_Avoid_: plugin, addon

**DefiladeSE**:
The Nexus mod #3 that most mods require first. It replaces the game-root DLL and adds the F9 in-game menu.
_Avoid_: loader, framework, core mod

**Game-root archive**:
An archive whose contents belong at the game root (e.g. DefiladeSE's DLL + `mods/DefiladeSE/`), not inside a single mod folder.
_Avoid_: root mod, system mod

**Standard mod**:
A mod whose archive contents go under `<game>/mods/<folder>`.
_Avoid_: regular mod

**API key**:
The player's personal Nexus API key, entered in the UI and stored only on the player's own PC.
_Avoid_: token, password, login

**Install registry**:
The manager's local record of which mods were installed, what kind they are, and which paths they created. Source of truth for uninstall.
_Avoid_: mods list, database

**Manual import**:
Installing a `.zip`/`.pck` downloaded by hand from Nexus when the API download is refused (free-account download key).
_Avoid_: offline install, local install

**Installed list**:
The list of mods the manager shows as installed. It is built by scanning `<game>/mods/` (folders placed by hand included), not from the install registry alone.
_Avoid_: registry list, known mods

**Search**:
Live search against Nexus: it fires once the query reaches 3 characters and the player pauses briefly (debounce). The most recent request wins.
_Avoid_: instant search, typeahead
