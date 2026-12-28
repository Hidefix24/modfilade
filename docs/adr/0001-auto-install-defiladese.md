# Auto-install DefiladeSE before dependent mods

When a player installs a mod that requires DefiladeSE and DefiladeSE is not already installed, the manager downloads and installs DefiladeSE first, then installs the requested mod. It checks whether DefiladeSE is already present before deciding, rather than always re-installing it.

Considered Options:

- Warn only and let the player install DefiladeSE themselves — simplest, but leaves a broken game for a non-technical player who installs a mod and sees nothing happen.
- Block installation until DefiladeSE is present — safe, but forces a separate manual step the player may not understand.

Consequences:

- The manager must be able to detect "DefiladeSE already installed" reliably (presence of `mods/DefiladeSE/` plus the replaced DLL, as recorded in the install registry) before doing anything.
- DefiladeSE's game-root install rule and DLL backup rule still apply whenever it is installed this way.
