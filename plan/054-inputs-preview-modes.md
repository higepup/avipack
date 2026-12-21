# 054 inputs preview: wireframe, solid, texture
status: done
depends: 050, 053

## goal
The placement preview on the Inputs page can show the models filled, not only as a wireframe: in a plain colour, or
with each material's base colour texture, so the user sees how an additional model sits on the model's surface.

## scope
- in: a `[ Wireframe | Solid | Texture ]` switch in the placement preview; Solid fills every material's faces (the
  shown additional model in the accent colour, the rest in grey), Texture with the base colour textures the Textures
  page uses (the user's choices included) where there are any; the same switch and note row shared with the
  material preview, which gets Solid too; a placeholder with "Read files again" for preview files without faces
- out: other maps, lighting, choosing textures from the Inputs page

## done when
- a UI test: Wireframe at first, Solid and Texture keep the view in place, textures loaded without a note, the look
  kept across tabs, an old preview file asks to read the files again; the material preview's Solid; snapshots

## spec
- doc/ui/previews.md: task 054: Wireframe, Solid and Texture in both previews
