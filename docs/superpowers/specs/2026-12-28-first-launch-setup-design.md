# First-launch setup

- Status: approved by the user on 2026-12-28 (single page)
- Why: a player who downloads the tool once must reach an installed mod alone.

## Design

One page shown instead of the catalogue while `setup_pending` is true. Four rows, each checked live:

1. Defilade folder: found automatically, or Browse. The only required step.
2. DefiladeSE: Install button. Can be skipped.
3. Downloads folder: must exist, or Browse.
4. Nexus API key: optional, Premium only.

"Browse mods" ends the setup and stays disabled until the game folder is valid. Settings has "Run setup again".

`setup_pending` is set when there is no config file, so players who already use the manager never see it.
Closing the window before the end shows the page again next time.

Detection: Steam's own folder is read from the Windows registry (`HKCU\Software\Valve\Steam`), and the
downloads folder from Windows, because both can be moved.

## Approaches

- Single page (picked): almost everything is detected, so one look is usually enough.
- Step-by-step wizard: more guided, but four pages of clicks.
- Banner in the catalogue: smallest, but easy to miss.
