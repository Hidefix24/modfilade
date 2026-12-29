# Turn mods on and off, updates, save backups, shared lists

- Status: the four features were picked by the user on 2026-12-29; the details below are the builder's calls
- Why: the useful parts of "Defilade Mod Management" (Nexus #208), without losing Modfilade's simplicity

## On and off
DefiladeSE skips the ids in `disabled_mods` of its own `defiladese_config.json`. Modfilade edits that list and
nothing else. Refused while Defilade runs, because the game rewrites the file. DefiladeSE itself has no switch.

## Updates
The version on a mod's Nexus page is often wrong, so the installed file is compared with the mod's current files.
Only mods installed with Modfilade are checked: the others have no known file.

## Save backups
Before each launch from Modfilade, the game's data folder is copied to `data/saves`, without logs, caches, mods and
DefiladeSE's settings. Same content as last time: no new copy. Ten are kept. Restoring first copies the current state.

## Lists
A list is the mods that are on. Using one turns its mods on and the others off. It is shared as plain text with Nexus
links; reading a list back only looks for those links, so any post with links works.

## Left out
Scanning mods for harmful code, load order, modded multiplayer, changes while the game runs, developer tools.
