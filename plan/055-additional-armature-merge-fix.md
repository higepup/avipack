# 055 additional models: one skeleton, children follow
status: done
depends: 043, 044

## goal
An additional model's rig is merged onto the main armature, not copied next to it: each of its bones becomes the main
bone it stands for (by name, else through the common humanoid bone set, else by place), and only the bones the main
armature has no counterpart for are added, below the main bone their parent became, so they follow it. Found with the
bee: its jeans' leg bones, named for the wrong side below the thigh (`Right_leg` > `Left_knee` > `Left_Foot`), were
added as a second leg chain under the hips, and the tail's own `Hips` became a second hips bone.

## scope
- in: `model::additional::match_bones` parents first: a name match only below the bone the parent matched, then the
  humanoid pair, then a child of the matched parent within 1 cm (`placedBones`, `warn-additional-bones-placed`);
  `unity::meta::humanoid_bones` takes a leg the names leave incomplete from the rig's shape (lowest path below the
  hips per side) and no longer lets a leaf `Hip_R` stand for the upper leg; a parented piece's root named like (or
  mapping to the same humanoid bone as) the bone it is attached to is that bone
- in: the default PhysBone rule: an added bone whose name says no kind takes the kind of its file's name
  (`Wolftail.01` of `Wolf-tail.fbx`)
- in: the Inputs tab does not list place matches as renamed
- out: arms from the rig's shape, a user-edited bone map, fitting a piece made for another body

## done when
- unit tests: misnamed legs mapped from the shape whichever way the rig faces, named legs and thighs-only rigs
  unchanged (`unity/meta/tests.rs`); the bee-like jeans bound to the main legs with toes and hip bones by place and only
  a pocket added, a name match under the wrong parent refused, a place match only within 1 cm, a parented root named
  like its bone merged (`model/additional/tests.rs`); added bones taking their file's chain kind (`rules/tests.rs`)
- the Blender test (`tests/blender_additional.rs`): jeans with the bee's leg names come out weighted to the main
  `UpperLeg` / `LowerLeg` bones with none of their own leg bones in the armature, a tail rigged from its own `Hips`
  parented to the hips adds no second hips and its chain is a PhysBone root
- the bee's own files (copies) re-derived and exported: one armature, 229 bones instead of 238, the hips holding only
  the main legs and the tail chain
- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace -j 2`

## spec
- [generation.md, additional models](../doc/generation/additional_models.md#additional-models-task-043) (one skeleton, children follow;
  attached to a bone)
- [config/basics.md, additional models in derived.json](../doc/config/basics.md#additional-models-in-derivedjson), [config/default_rules.md](../doc/config/default_rules.md) (physbones)
