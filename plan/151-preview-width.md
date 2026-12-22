# 151 smaller previews, dragged wider or narrower per page
status: done
depends: 137, 142

## goal
Asked for by the user (2026-12-22), with the Toggles list getting one more column: "this will make the list wider, so
decrease the default toggle preview size on the right (since this is consistent, all other pages previews will be
smaller). The preview size should be draggable though, and should be persistent, and should be overriden per page."

## scope
- in:
    1. a smaller usual size, the same on every page with a preview
    2. the line between content and preview is dragged (or moved with the arrow keys); a double-click puts the usual size
       back
    3. the size is kept per page in `settings.json` on this computer, as a share of the page's width
- out: the Toggles list's new column, the lists' own widths (tasks 100, 105)

## done when
- UI tests: a drag changes only that page, the size survives a restart, a double-click resets it, the arrow keys move the
  line, the limits hold in a small window, the 3D view keeps its angle and zoom; bad values in the file are ignored
- the snapshots of Toggles, Meshes & variants and Textures looked at 1600 and 1100 wide
- `cargo test -p avipack`, `cargo fmt --check`, `cargo clippy -p avipack --all-targets -- -D warnings`

## spec
- [ui/shell.md](../doc/ui/shell.md) "pages with a preview"
- [storage.md](../doc/storage.md) "what goes where"
