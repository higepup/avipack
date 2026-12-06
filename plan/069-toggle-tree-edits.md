# 069 toggles tree: drag and drop, right-click menu, copy / paste / duplicate, undo
status: done
depends: 068

## goal
The menu tree is edited like a file tree: rows are dragged to reorder them and to move them into and out of
submenus, a right-click menu (with icons) has Copy, Paste, Duplicate, Delete, New submenu and Add toggle, the usual
keys do the same, and Ctrl+Z / Ctrl+Shift+Z / Ctrl+Y undo and redo the edits made in the Toggles part.

## scope
- in: drag a toggle, shape key toggle / slider or submenu; drop before / after an entry, before a submenu, or into a
  submenu or the top menu; a line or an outline shows where it lands
- in: copy / paste / duplicate of toggles and submenus (with what is in them); paste goes into the picked submenu
  or top menu, or right after the picked entry; duplicate right after the original
- in: keys while no text field has the keyboard: Delete, Ctrl+C, Ctrl+V, Ctrl+D, Ctrl+Z, Ctrl+Shift+Z, Ctrl+Y
- in: undo / redo of every change made in the Toggles part (the tree and the picked entry's settings), typing in one
  field or one drag being one step
- out: undo in the other parts; a selection of several rows

## done when
- unit tests for paste / duplicate placement and moves in `menu_tree`
- UI tests: the shortcuts (copy, paste, duplicate, delete, undo, redo, none while typing), paste next to the picked
  entry and into the picked submenu, duplicate, the right-click menu, drag reordering and into / out of a submenu
- fmt, clippy, workspace tests pass

## spec
- doc/ui.md: built (task 069)
