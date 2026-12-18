# 095 meshes and shape keys: "Add toggle" in the right-click menu
status: done
depends: 058, 069, 077, 082

## goal
A mesh's row (Meshes & variants) and a shape key's row (Shape keys) get a right-click menu (also Shift+F10 / the
menu key) with "Add toggle": it makes a toggle that switches that mesh on / off, or moves that key between 0 and 1,
already set up, so the user doesn't have to go to the Toggles page for the common case.

## scope
- in: the mesh name in the Base's and a variant's meshes table, the key name in the Shape keys table; the menu is
  the one the lists edited like a file tree use (`list_edit::row_menu`)
- in: the toggle: labelled after the mesh or key the way toggles are named after their action (task 047, a key's
  label without its on / off word as a key's toggle gets it), numbered when taken; in the top menu; saved; both
  platforms; its start state from the mesh's or key's current state (a mesh shown at start starts on, a hidden one
  off, also per variant; a key at its default value); a key also gets the purpose Toggle
- in: no duplicates: when a toggle that does nothing but switch that mesh, or move that key, exists, the row is
  greyed and says which toggle on hover
- out: other rows in the menus (copy, delete, ...); material swaps; cyclers

## done when
- unit tests for making the toggles (label, start state, duplicates, a key's purpose)
- UI tests add a toggle from a mesh's and a shape key's right-click menu and check the saved config, and find the
  row greyed once the toggle exists
- doc/ui.md and doc/config.md describe it
- fmt, clippy, workspace tests pass

## spec
- doc/ui.md: toggle label from its action (task 047), right-click menus (tasks 069, 077), Hidden (task 082)
- doc/config.md: shape key purposes, toggles; doc/architecture.md: UI structure
