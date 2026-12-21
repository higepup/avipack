# 044 additional models: bone matching through a humanoid map
status: done
depends: 043

## goal
When an additional model follows the armature, find its bones in the main armature also when their names differ:
first by name, then by mapping both armatures to the common humanoid bone set and pairing the bones that map to the
same humanoid bone (`J_Bip_C_Hips` / `Hips` / `pelvis`), so clothing rigged on another naming scheme is bound to the
main bones instead of getting a second set of bones.

## scope
- in: `model::additional::match_bones` (name first, then the humanoid mapping of both armatures; each main bone
  matched once) used by `merge` for armature-linked pieces; a lenient humanoid mapping
  (`unity::meta::humanoid_bones`: the bones that map even when the rig as a whole doesn't) shared with
  `map_humanoid`; the matches stored in `additionalModels[].humanoidBones` and `bones`
- in: warnings: the humanoid pairs (`warn-additional-bones-humanoid`, info), humanoid bones without a partner
  (`warn-additional-bones-unmatched`, warning); unmatched bones are added as before; offsets checked for the pairs
- in: the export renames the piece's vertex groups to the matched main bones (already through `bones`; a group
  already named like the target gets the weights added)
- in: the Inputs tab row: bones matched, how many through the humanoid rig (pairs on hover), not counted as renamed
- out: a user-edited bone map, matching by bone positions or fuzzy names, parented pieces (their bones are always
  added), fitting a piece made for another body

## done when
- unit tests of the matching: same names, differing names (`Hips` / `J_Bip_C_Hips` / `pelvis`), a name match winning
  and each main bone matched once, unmatched humanoid bones added with the warning, offsets for the pairs, parented
  pieces unaffected (`model/additional/tests.rs`)
- the Blender test (`tests/blender_additional.rs`): the outfit's VRM-named `J_Bip_C_Chest` comes out weighted to the
  main `Chest`
- the UI test shows "bones matched" and "through the humanoid rig" on the row
- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace -j 2`

## spec
- [generation.md, additional models](../doc/generation/additional_models.md#additional-models-task-043) (bones named differently)
- [config/basics.md, additional models in derived.json](../doc/config/basics.md#additional-models-in-derivedjson)
- [ui.md, task 044](../doc/ui/inputs.md#additional-models-bones-matched-through-the-humanoid-rig-task-044)
