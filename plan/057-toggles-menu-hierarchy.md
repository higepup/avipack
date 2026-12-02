# 057 toggles: the menu as a hierarchy
status: done
depends: 025, 047

## goal
The Toggles part shows the toggles' menu as a tree: the user names the top menu and gives it an icon and a colour,
makes submenus in a hierarchy, names them, and adds toggles on the level picked in the tree.

## scope
- in: the top menu's name (placeholder the avatar's name), icon (image file, file dialog) and colour (`#rrggbb`,
  picker, clearable), stored in `menu.top` (data model from commit e8df2f9)
- in: the tree of submenus from `menu.submenus` and every path the toggles, shape key toggles and sliders use, with
  their entries; pick a level; "New submenu" under the picked level, "Add toggle" on it
- in: rename a submenu (every path under it follows; onto an existing name it merges and says so), move it to
  another parent, delete it (its entries and submenus move up), icon and colour per submenu
- in: a toggle's (and a shape key toggle's / slider's) level picked from a dropdown instead of typed
- out: the Unity / Resonite writers using the menu config (task 056); setting the menu order (display order only, as
  before); drag and drop (the app has no drag pattern, the lists use move buttons); undo (the app has none)

## done when
- unit tests for the tree logic: levels, new submenu names, rename rewrites paths and merges, delete moves up,
  moving a toggle within its level
- a UI test drives it: top name / icon / colour stored, submenu and nested submenu made, toggle added on the picked
  level, rename rewrites paths (merge note), delete moves toggles up, a toggle and a shape key toggle moved by the
  dropdown; snapshots looked at
- fmt, clippy, workspace tests pass

## spec
- doc/ui.md: built (task 057)
- doc/config.md: toggles (menu)
