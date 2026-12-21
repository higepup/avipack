# 086 Shape keys: bake a key into the mesh at its value
status: done
depends: 006, 075

## goal
A shape key the avatar doesn't need can be baked: built into its mesh at its value and left out of the outputs, so
the avatar carries fewer keys. Asked for by the user: a Bake switch in Shape keys, greyed out (and not baked) while
the key is used for something.

## scope
- in: `bake` per key in the config; the Bake checkbox next to the key's value, greyed out with the reason while the
  key has a purpose or a toggle / cycler moves it
- in: the export mixes each baked key into its mesh at its value and removes it (the other keys keep their shapes,
  also those relative to the baked key); clones are made from the baked mesh
- in: the writers and the re-import check treat the files as having no baked keys (no load weight, Unity blend
  shape indices counted without them)
- out: baking a key of a mesh with absolute shape keys (an info, the key stays)

## done when
- core tests: bake in and out of the JSON, only unused keys are baked, no load weight for a baked key
- Blender test: baked keys are not in the FBX or GLB, a used key with Bake on stays, no re-import errors; the bake
  keeps a key relative to the baked one in shape (checked by hand in Blender)
- UI test: Bake greyed out for a toggle's key, saved once the key is not used, not applied when used again
- doc/config.md, doc/generation.md, doc/ui.md updated
- fmt, clippy, workspace tests pass

## spec
- doc/config.md: shape keys, bake
- doc/generation/model_file.md: blender -> model file, baked shape keys
- doc/ui.md: Bake
