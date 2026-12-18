# 097 toggles tree: icons for what a toggle changes
status: done
depends: 068, 078

## goal
A toggle's row in the toggles tree shows what kind of toggle it is: icons for the meshes it shows or hides, the
shape keys it moves and the materials it swaps.

## scope
- in: toggles, cyclers (from their options) and shape key sliders in the tree; a material icon; the kinds in the
  row's accessibility description and on hover over the icons
- out: the icons elsewhere (the mesh toggle icon's menu, task 096, keeps the switch / ring)

## done when
- a UI test finds the kinds in a toggle row's description, each once, in order
- doc/ui.md describes it
- fmt, clippy, workspace tests pass

## spec
- doc/ui.md: the toggles tree (tasks 057, 068), cyclers (task 078)
