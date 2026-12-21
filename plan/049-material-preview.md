# 049 material preview: a purple wireframe of the material's part of the mesh
status: done
depends: 005, 012, 037

## goal
Materials are often not named in a telling way (`Material.002`), so it is hard to tell which texture they need.
Show, next to the texture assignment, the part of the model each material is on as a wireframe in the app's purple.

## scope
- in: the derive script writes per model file the edges of each material's faces (world space, modifiers except
  the armature, rest pose), capped per material, as a small binary file in the project cache named by the input's
  hash; an unchanged model whose file is gone is read again; files of inputs that are gone are deleted. Additional
  models' files with their merged material names
- in: the reader (`avipack_core::model::wireframe`): format, merging, a thinned whole-model context, the orbit camera
  (framing, projection, orbit, zoom, pan)
- in: Avatar setup › Textures: a preview box beside the materials table (under it when narrow) for the material
  whose name was clicked (the first by default): the material's edges in the accent colour, darker with depth, the
  rest of the model faint behind them; drag / Shift+drag / scroll / double-click, and the keyboard; drawn with egui's
  painter, the mesh kept while nothing changes; placeholders when there is no preview or the material has no faces
- out: shading or textures in the preview (a wireframe is enough to recognise the part), picking a material by
  clicking the model, a preview in Validation or the texture menus, previews of decimated copies

## done when
- unit tests of the format (round trip, broken files), thinning, merging with renames, reading the cache files, the
  camera (framing fits at any angle, axes, zoom / pan limits) and the mesh the view draws
- `tests/derive_reuse.rs`: a missing preview reads the model again; a removed input's preview is deleted
- a UI test: the first material is shown, clicking another shows it, drag / Shift+drag / scroll / arrow keys / Home
  change the view as described, the placeholder without the cache file and the preview back after reading again;
  snapshots of the preview (`AVIPACK_UI_SNAPSHOTS`)
- `tests/blender_derive.rs` (with Blender): the script's file for the test model (.blend and FBX): materials, edge
  counts, world bounds; modifiers applied but not the armature

## spec
- doc/generation/material_preview.md: material preview
- doc/storage.md: cache
- doc/ui/previews.md: task 049: material preview
