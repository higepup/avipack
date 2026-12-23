# 164 scrolling with the middle mouse button
status: done
depends: 037, 154

## goal
A middle click, or holding the middle button, scrolls whatever scrolls under the pointer, as in browsers on Windows
(asked for by the user, 2026-12-23).

## scope
- in: every scroll area of the app, down and sideways, with a marker, a fitting cursor and a speed that grows with the
  distance
- in: a check that a new scroll area gets it too
- out: another meaning for the button where it has one (3D previews, curve editor), settings for it

## done when
- a click scrolls until the next click, which presses nothing; a held button scrolls until it is let go
- the innermost area with something to scroll is picked, and stays picked
- long lists scroll steadily, also while their rows change height
- over a 3D preview and the curve editor nothing scrolls

## spec
`doc/ui/shell.md` "scrolling with the middle mouse button", `doc/architecture.md` UI (long lists, scroll areas)
