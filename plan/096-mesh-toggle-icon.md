# 096 meshes: a toggle icon that opens the mesh's toggle
status: done
depends: 057, 095

## goal
A mesh that a toggle shows or hides has a toggle icon after its name in Meshes & variants; a click takes the user
to the Toggles page with that toggle picked, ready to edit.

## scope
- in: the Base's and a variant's meshes table; toggles with a mesh action on the mesh and cyclers with an option
  that sets it; several toggles: a click opens a menu of them first; the Toggles page picks the toggle, opens its
  submenus and scrolls it into view
- out: shape keys and materials (an icon on their rows); the clones table

## done when
- a unit test for which toggles belong to a mesh (cyclers too)
- a UI test clicks the icon of a mesh with one toggle and of one with two (through the menu) and finds the Toggles
  page with the toggle picked
- doc/ui.md describes it
- fmt, clippy, workspace tests pass

## spec
- doc/ui.md: Add toggle (task 095), the toggles tree (tasks 057, 068), Off meshes (task 072)
- doc/architecture.md: UI structure
