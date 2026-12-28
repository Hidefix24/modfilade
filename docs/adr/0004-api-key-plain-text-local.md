# API key stored in plain text on the player's PC

The player's personal Nexus API key is stored in a local config file in the manager's data folder, in plain text, and never shown again once entered.

Considered Options:

- Ask for the key at every launch — nothing is stored, but a player re-enters it on every use.
- Masked field with local storage — same storage, but the key is hidden in the UI after entry.

Consequences:

- The key never leaves the player's own machine and is never shared with anyone else; there is no server, no account, and no embedded default key.
- Anyone with access to the player's PC can read the key from the config file. This is accepted for a local-only tool; the key can be regenerated on Nexus if it is exposed.
