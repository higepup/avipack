# 047 toggles: name a new toggle after its action
status: done
depends: 025

## goal
A new toggle is named after what it switches: while its label is still the default one, picking the mesh or shape
key of an action sets the label to that name, so the user doesn't have to type it.

## scope
- in: the Toggles editor: picking the mesh of a "Show / hide mesh" action or the key of a "Set shape key" action
  renames a toggle whose label is "Toggle" or a numbered default ("Toggle 2"); a taken name is numbered; variant
  start states follow the rename
- in: whenever the label is still a default one, not only for the first action
- out: a label the user typed (never overwritten); material swap actions; sliders and single-key toggles in Shape
  keys (they have no default label, an empty label shows the key's name)

## done when
- unit tests for the "is default label" logic and the label a pick gives
- a UI test drives it: mesh pick, shape key pick, numbered default, taken name, typed label kept

## spec
- doc/ui/shell.md: config editors, toggle label from its action
- doc/config.md: toggles
