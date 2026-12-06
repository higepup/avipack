# 068 toggles tree: icons, counts, no selection arrow
status: done
depends: 057, 058

## goal
The Toggles part's menu tree reads like a file tree: an icon in front of every row (one for submenus, one per
toggle type), a submenu's entry count in brackets after its name, and `▸` / `▾` only as a submenu's open / close
arrow, never as the mark of the picked row.

## scope
- in: a tree row widget for the menu tree: `[▾][icon] name (n)` with the note on the right; the picked row in
  inverse video without the `▸` that `widgets::list_item` draws for the current row
- in: icons drawn by hand (the bundled font has no such glyphs): submenu (folder, also the top menu), toggle,
  shape key toggle, slider
- in: `Submenu (1)` instead of the note `1 entry` / `0 entries`
- out: the other lists (variants, PhysBones, colliders) keep `list_item` with its `▸`

## done when
- a UI test: a submenu row shows `(n)` with the count of what is in it; with a toggle picked no `▸` is drawn in the
  tree (every submenu open)
- fmt, clippy, workspace tests pass

## spec
- doc/ui.md: built (task 068)
