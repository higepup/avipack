# 105 the side list's width per project and page
status: done
depends: 100

## goal
The dragged width of a page's list (Meshes & variants, Toggles, PhysBones) is kept per project and per page,
instead of one width for every project.

## scope
- in: the settings keep the widths by project id and page; the old single width is dropped
- out: other panels (the messages drawer's height)

## done when
- the resize UI test checks the width saved for the project and page, another page unchanged, the settings file
- doc/ui.md and doc/storage.md describe it
- fmt, clippy, workspace tests pass

## spec
- doc/ui.md: the resizable side list (task 100); doc/storage.md: settings
