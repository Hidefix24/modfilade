# App icon

- Status: drawing picked by the user on 2027-01-01 (sketch 1 of 3)
- Why: the program had no icon of its own, so Windows showed a default one.

## Design

A gold tank whose turret is a puzzle piece fitting into the hull, on the app's black plate with the
clipped corner. Original drawing: no Defilade artwork. 16 to 24 px use a simpler drawing without the
frame. `icon.ico` goes in the exe (`build.rs`), `icon.png` on the window, `icon.svg` is the source of
the large drawing.

## Approaches

- Turret as a puzzle piece (picked): the tank stays readable when small.
- Tank inside a puzzle piece: says "mods" best, but the tank is tiny.
- Tank split in two pieces: strong contrast, confusing when small.
