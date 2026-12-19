# 100 the side list is resizable
status: done
depends: 025, 037

## goal
The list on the left of Meshes & variants, Toggles and PhysBones can be made wider or narrower by dragging its edge.

## scope
- in: a handle between the list and the detail (drag, Left / Right with the focus, double-click for the usual
  width), limits, one width for the three pages saved in the settings
- out: the app's own side panel (the setup list), which egui already resizes

## done when
- a UI test drags the handle and moves it with the arrow keys, and finds the width in the settings
- doc/ui.md and doc/storage.md describe it
- fmt, clippy, workspace tests pass

## spec
- doc/ui.md: list / detail pages; doc/storage.md: settings
