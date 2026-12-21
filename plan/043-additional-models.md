# 043 additional models: clothing and hair from other model files
status: done
depends: 006, 024, 025

## goal
Let the user add more model files (.blend, FBX, glTF, GLB) to a project, each either following the main armature by
bone names (clothing) or attached to one bone (hair, props), and use their meshes everywhere like the main model's.

## scope
- in: a new input kind in `inputs.json` (`additionalModel`: mode, bone), hashed and read by Blender like the model,
  kept while unchanged; the merge into the derived model (`model::additional`): bones the main armature lacks,
  parented pieces and their own bones, name clashes, warnings; the humanoid mapping from the main model's bones only
- in: the export imports each file into the main scene with the merged names, bakes it like the main model and binds it
  to the main armature (`avipack_additional.py`); the FBX, GLB and both packages hold its meshes like the main ones
- in: the Inputs tab's "Additional models" section (add, mode, bone, remove, what was read and renamed), the mesh's
  file in Meshes & variants
- out: matching bones whose names differ (a bone map), moving a piece to fit another body, more than one armature in
  the output, dropping files as additional models (a dropped model still replaces the main one)

## done when
- unit tests of the merge (linked, parented, missing and clashing bones, renamed meshes and materials, offsets,
  without armatures), of the inputs records and of the reuse without Blender
- a Blender test (`tests/blender_additional.rs`): a clothing FBX on the test humanoid's bones and a separately rigged
  hair `.blend` parented to the head come out in the FBX and GLB bound to the right bones, in place, with the
  packages holding their meshes and the inputs untouched; changing the mode is merged again without Blender
- Unity and Resonite writer tests with a merged piece (`prefab/tests.rs`, `resonite_writer.rs`)
- a UI test driving the mode, the bone and remove; the snapshot renders looked at
- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace -j 2`

## spec
- [generation.md, additional models](../doc/generation/additional_models.md#additional-models-task-043)
- [storage.md, what goes where](../doc/storage.md#what-goes-where)
- [config/basics.md, additional models in derived.json](../doc/config/basics.md#additional-models-in-derivedjson)
- [ui.md, task 043](../doc/ui/inputs.md#additional-models-task-043)
