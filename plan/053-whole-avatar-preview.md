# 053 material preview: the whole avatar
status: done
depends: 051

## goal
The preview on the Textures page can show the whole avatar, not only the picked material: where the material is on
the whole model, and the whole model with every material's texture, so the user sees the textures together.

## scope
- in: a `[ Material | Whole avatar ]` switch beside `[ Wireframe | Texture ]`; Whole avatar frames the whole model
  with a camera of its own; Wireframe shows the picked material on the whole model, Texture every material with its
  own base colour texture, all faces sorted back to front together
- out: the placement preview of task 050, other maps, lighting

## done when
- a unit test: surfaces of several textures sorted together, one mesh per texture change
- a UI test: the switch, picking another material keeps the whole avatar, the textured whole avatar, back to the
  material; snapshots

## spec
- doc/ui/previews.md: task 049: material preview (whole avatar)
