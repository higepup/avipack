# 077 PhysBones: Del deletes the selected chain, right-click menu
status: done
depends: 025, 069

## goal
In PhysBones, Del deletes the selected chain (as the delete button does), and a chain (and a collider) has a
right-click menu (also Shift+F10 / the menu key) like the toggles tree's (task 069): Delete, Duplicate, Copy
settings, Paste settings (onto this chain; colliders kept), and the undo the toggles tree has, if it fits.

## scope
- in: the PhysBones list in crates/app/src/views/config/physbones.rs; reuse the toggles tree's menu and key handling
  rather than a second copy; strings translatable
- in: Del only acts when no text field has focus
- out: drag and drop of chains

## done when
- UI tests: Del on a selected chain removes it from the config and selects a neighbour; Del while typing in a field
  does not; the right-click menu's entries do what they say
- doc/ui.md updated
- fmt, clippy, workspace tests pass

## spec
- doc/ui.md: PhysBones, toggles tree (task 069); doc/architecture.md: UI structure
