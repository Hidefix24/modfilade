# Live search with a 3-character threshold and debounce

Search runs as the player types, once the query reaches 3 characters and after a brief pause since the last keystroke. The most recent request wins; earlier in-flight results are discarded.

Considered Options:

- A Search button plus Enter — fewer Nexus calls, but an extra step for a player who wants to browse.
- Live from 2 characters, or on every keystroke — more responsive, but floods Nexus with requests.
- The 3-character + debounce rule — the middle ground: it filters out accidental keystrokes and batches typing into one request.

Consequences:

- The UI needs a debounce timer (e.g. `ui.Cmds.after`) and a request-generation counter so stale results never overwrite newer ones.
- Empty or < 3-character queries show no results rather than calling the API.
