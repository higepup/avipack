# 051 material preview: the texture on the material's faces
status: done
depends: 049

## goal
The material preview can show the material's faces filled with its base colour texture instead of the purple
wireframe, so the user sees whether the texture assigned fits the part.

## scope
- in: the derive script also writes each material's faces as triangles with the render UV map (wireframe format
  version 2; version 1 still read, and read again by the next derive)
- in: a `[ Wireframe | Texture ]` switch on the preview; Texture draws the faces with the base colour the material
  uses now, sorted back to front and shaded by facing, the faint model around them; a note without a texture, while
  it loads, or when it can't be read
- out: other maps (normal, metallic…), lighting, the placement preview of task 050 (stays a wireframe)

## done when
- unit tests: the format (round trip with surfaces, version 1, a bad triangle index), surfaces through merge /
  translate / thinning, the surface mesh (back to front, shading, UVs, the white pixel without a texture)
- `tests/derive_reuse.rs`: an old-format preview reads the model again
- `tests/blender_derive.rs` (with Blender): the faces and UVs of the test model's materials
- a UI test: the switch, a textured material, one without a texture; snapshots

## spec
- doc/generation/material_preview.md: material preview
- doc/ui/previews.md: task 049: material preview (texture)
