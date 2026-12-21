# 062 meshes & variants: a preview like the textures page
status: done
depends: 049, 051, 053, 054

## goal
The Meshes & variants page of Avatar setup gets the same preview as the Textures page, so the user sees which part
of the model a mesh is and what the Base or a variant keeps, without opening the model in Blender.

## scope
- in: the preview column on the right of a wide page (under the meshes table on a narrow one), reusing
  `wire_view` and the material preview's look: `[ Mesh | Whole avatar ] [ Wireframe | Solid | Texture ]`; a mesh's
  name in the Base or variant table picks it (inverse video while shown, the first mesh at first); Whole avatar
  shows what the Base or the picked variant keeps, the picked mesh in the accent colour, the meshes it leaves out
  faint; the note "not in <variant>" when the picked mesh is removed there
- in: the wireframe file says which mesh each stretch of a material's edges and faces comes from (format version 3,
  `MeshPart`), so a mesh is picked out exactly even when meshes share a material; files from before are read again
  by the next derive (`is_current`), and meanwhile a material counts as on every mesh that has it in a slot
- out: showing decimation (a decimated mesh or copy is drawn with all its faces), mesh copies as their own entries

## done when
- core unit tests: parts survive encode / parse, append and the merge's mesh renames; `of_meshes` picks the right
  edges and faces; the slot fallback for older files
- a UI test: the preview beside the meshes, clicking a mesh shows it, Whole avatar for the Base and for a variant
  that removes a mesh, the "not in" note
- `cargo build --all-targets` and `cargo test` pass

## spec
- doc/ui/previews.md: task 062: mesh preview
- doc/generation/material_preview.md: material preview (the wireframe file's meshes)
