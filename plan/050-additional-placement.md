# 050 additional models: spacing, position offset, placement preview
status: done
depends: 043, 049

## goal
An additional model made for another body, or exported at another place, can be moved into place, and the user
can see where it sits on the avatar while moving it. The Additional models box has more room between its models.

## scope
- in: more space between the models in the Additional models box, a thin line between them
- in: an offset per additional model (X / Y / Z in centimetres, Blender's axes) in `inputs.json`, copied into
  `derived.json`; the merge uses the moved bone heads (added bones, the 1 cm offset check); the export moves the
  file's top-level objects before the transforms are baked; the material preview shows the moved part
- in: a placement preview in the Inputs tab, drawn like the material preview: the main model faint, the
  additional models in a second colour, the one being placed in the accent colour, moved live by its offset; on the
  right of the page when wide, under the box when narrow; a placeholder when a model was not read yet
- out: rotation and scale, dragging the model in the preview, fitting a piece to another body

## done when
- unit tests: the merge with an offset (added bone heads, the offset check), the wireframe reader (offset in the
  merged view, one file alone), the settings round trip
- a UI test: the rows are spaced, the offset fields change `inputs.json` and mark the inputs to be read again, the
  preview shows the picked model and follows the offset; snapshots (`AVIPACK_UI_SNAPSHOTS`)
- `tests/blender_additional.rs` (with Blender): an offset moves the exported piece

## spec
- doc/generation/additional_models.md: additional models
- doc/storage.md: project files (`inputs.json`)
- doc/ui/inputs.md: task 050
