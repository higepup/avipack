# 101 toggles tree: pick several entries, move them together
status: done
depends: 069

## goal
Several toggles (and sliders) are picked together with Ctrl+click and Shift+click and moved in one drag.

## scope
- in: Ctrl+click adds / takes away, Shift+click a range in the tree's order, the look of rows picked together, a
  note under the tree; a drag moves them all in order, as one undo step
- out: submenus picked together; copy, delete, ... on several at once

## done when
- a UI test picks with Ctrl and Shift, drags into a submenu, undoes, and checks the order
- doc/ui.md describes it
- fmt, clippy, workspace tests pass

## spec
- doc/ui.md: the toggles tree (tasks 068, 069)
