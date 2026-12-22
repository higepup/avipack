# 155 the setup list is dragged wider, narrower or down to its icons
status: done
depends: 142, 151

## goal
Asked for by the user (2026-12-22): "the left sidepanel should be draggable, and moving it to the left too much would
collapse it into buttons, remove this button" (the collapse button), and "rename "platforms" to "resonite" and remove
the resonite submenu".

## scope
- in:
    1. the setup list's right edge is dragged (or moved with the arrow keys) to resize it; far to the left it snaps to its
       icons, and from there back to the names
    2. the collapse button, its icons and its texts are gone
    3. the width and the collapsed state are kept in `settings.json`; a small window doesn't change them
    4. the group "Platforms" is called "Resonite" and holds Resonite's pages directly, without the entry "Resonite"
- out: the lists inside the pages (tasks 100, 105)

## done when
- UI tests: one drag resizes, collapses and expands without flicker and is saved when it is let go; the limits hold in a
  small window without changing what is saved; the arrow keys and a double-click work; the width survives a restart;
  settings without a width still load; no Resonite group without Resonite
- the snapshots of the list wide, at its narrowest and collapsed, with and without Resonite, looked at
- `cargo test -p avipack`, `cargo fmt --check`, `cargo clippy -p avipack --all-targets -- -D warnings`

## spec
- [ui/shell.md](../doc/ui/shell.md) "the setup list is resizable and collapses to its icons"
- [ui/resonite_pages.md](../doc/ui/resonite_pages.md) "Resonite's pages in the setup list"
- [storage.md](../doc/storage.md) "what goes where"
