# 079 Meshes & variants: original triangles beside the decimated count, decimated topology in the preview
status: done
depends: 007, 062

## goal
On Meshes & variants, a decimated row's "Triangles after" also shows the mesh's original count in brackets
(`34 206 (68 412)`). The mesh preview can show the meshes as they will be after decimation, not only their full
faces; computing that may lag, so it is a switch of the preview that starts on the original topology.

## scope
- in: the after cell of the Base's and a variant's meshes table (crates/app/src/views/config/variants.rs)
- in: a quadric simplification of the preview's own faces per mesh at the row's ratio (core, `meshopt`), cached per
  mesh and ratio; a switch `[ Original | Decimated ]` in the mesh preview (`config::mesh_preview`), Original first
- out: Blender's real collapse for the preview (an extra Blender run per ratio change); the material preview on the
  Textures page

## done when
- a core test: a mesh's faces simplified to a ratio keep about that share of triangles, edges follow the faces,
  UVs and material split kept
- UI test: a decimated row shows the original count in brackets; the Decimated switch draws fewer edges
- doc/ui.md and doc/generation.md updated
- fmt, clippy, workspace tests pass

## spec
- doc/ui/meshes.md: Meshes & variants, mesh preview (task 062); doc/generation/material_preview.md: material preview, decimation
