# Confirm before replacing an existing mod folder

Re-installing a mod whose destination folder already exists asks for confirmation before the old folder is removed and replaced.

Considered Options:

- Replace silently — fastest, and the common case is a mod update; the old version is discarded with no safety net.
- Move the old folder aside as a backup — keeps a recovery path, but leaves stray folders and implies a restore feature that does not exist.

Consequences:

- The install flow has a confirmation step only when the destination already exists; first installs are unaffected.
- The install registry entry is updated only after the replacement succeeds.
