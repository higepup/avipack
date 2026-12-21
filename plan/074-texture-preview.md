# 074 texture 2D preview: lightbox on click, larger preview on hover
status: done
depends: 051

## goal
Texture thumbnails show the image itself bigger:
1. Left-click on a texture thumbnail opens a lightbox: the texture large over a dimmed app, with its file name,
   size in pixels and role; closes with Esc, a click outside or a close button.
2. Hovering a texture thumbnail shows a larger 2D preview of the texture in the hover tooltip (next to the text
   that is already there).
Right-click keeps opening the texture menu (task 042).

## scope
- in: every texture thumbnail (`thumbnail_target` and the like) in Textures, Unused files, single maps; loading a
  larger image than the thumbnail off the UI thread, cached
- out: editing textures

## done when
- UI tests: a left-click opens the lightbox, Esc closes it; hover shows the preview; right-click still opens the menu
- doc/ui.md says how it works
- fmt, clippy, workspace tests pass

## spec
- doc/ui/textures.md: textures; doc/architecture.md: UI structure, jobs
