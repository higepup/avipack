# 103 toggles: a preview of what the toggle changes
status: done
depends: 049, 062, 102

## goal
A picked toggle shows a preview: the meshes it shows or hides, or for a shape key toggle the key's mesh Off and On.

## scope
- in: the derive writes the shape keys (preview file version 5: each mesh's own vertices, edges, per key the moved
  vertices); the preview under the toggle's settings: one view for meshes, Off and On views for shape keys; a note
  with "Read files again" while the file has no shapes
- out: material swaps; a cycler's options one by one (it shows its meshes); sliders

## done when
- unit test: the shape keys through the file, a key mesh shaped and its moved edges
- Blender test: the derive writes the test model's keys (moved vertices, offsets, a key that moves nothing)
- UI test: a key toggle shows Off and On views that differ, a mesh toggle one view, a missing key the note
- doc/generation.md and doc/ui.md describe it
- fmt, clippy, workspace tests pass

## spec
- doc/generation/material_preview.md: material preview; doc/ui.md: previews, the toggles tree
