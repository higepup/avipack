# Additional models
Part of the generation docs ([index](../generation.md)): clothing and hair from other model files: modes, bones, name clashes, what a read changed, the merged model, export, offset.

## additional models (task 043)
More model files (.blend, FBX, glTF, GLB) merged into the main model, so clothing or hair kept in its own file is part
of the avatar. Code: `avipack_core::model::additional` (`merge`, pure Rust), `scripts/blender/avipack_additional.py`
(the export's part); inputs in `inputs.json` (storage.md), the result in `derived.json` (doc/config/basics.md, data model).
- **two modes**, chosen per file (Inputs tab): **follows the armature** (`armatureLinked`, the default: clothing
  rigged to bones named like the main armature's) and **attached to a bone** (`parented`: hair, props, anything that
  moves with one bone). The main model always defines the armature and the humanoid mapping
- **derive**: each file goes through `derive.py` like the main model (its own pick of armature and meshes, its scene,
  its `warn-blender-*` warnings marked with `additionalModel = <file name>`; a parented piece without an armature gets
  no `warn-blender-no-armature`). An unchanged file (same hash, data from this app version) is not read again. A file
  Blender can't read is an error `warn-additional-unreadable` and is left out; the rest is derived. Then `merge` runs on
  every derive (the mode and bone are inputs too, so changing them needs no Blender): `derived.model` is the merged
  model, `mainModel` the main one alone, `additionalModels` each file's data and name mapping
- **bones, follows the armature**: a bone named like a bone of the main armature *is* that bone (its weights go to
  it). A bone the main armature lacks (skirt or sleeve bones) is **added** to the main armature, under the bone its
  parent became, a root bone under the main armature's first root bone; it keeps its rest place
  (`warn-additional-bones-added`, info). Decided over dropping those weights: extra clothing bones are what PhysBones
  are for. Shared bones whose heads are more than 1 cm apart get `warn-additional-bones-offset` (made for another body;
  nothing is moved). Without an armature of its own the file is attached like a parented one to the automatic bone
  (`warn-additional-no-armature`, info)
- **attached to a bone**: to the user's bone, else automatically the humanoid head, else a bone named `head`, else the
  first root bone (a chosen bone the armature doesn't have: `warn-additional-bone-unknown`, the automatic one is used).
  The piece **keeps its place** as modelled in its file (world space; nothing is snapped to the bone). Its own
  armature is not kept as a second armature: its bones are **added to the main armature below that bone** (same rest
  place and roll), so its meshes stay skinned to them and they can be PhysBone chains (the default rules see `HairRoot`
  as hair; an added bone whose name says no kind takes the kind of its file's name, `Wolftail.01` of `Wolf-tail.fbx`
  is a tail, task 055). A root bone of the piece **named like the bone it is attached to, or mapping to the same
  humanoid bone** (a tail rigged from its own `Hips`, attached to the hips; a `J_Bip_C_Head` hair root on the head)
  *is* that bone: its weights go to it and its children are added below it (task 055; before, it became a second
  `Hips_Wolf-tail` and the tail's PhysBone chain started at a copy of the hips). Only that root: the rest of a parented
  piece is always added. A mesh its armature doesn't deform is skinned to the bone holding it (bone parent) or else to the attached
  bone, with full weight, like a bone-parented mesh of the main model. Decided over a separate small armature under
  the bone: one armature keeps the FBX, the humanoid, the Resonite rig and the bone counts simple
- **name clashes**, in input order, never changing the main model: a mesh named like a mesh or the armature object of
  the main model or of an earlier file, a material named like an earlier material, and an added bone named like any
  bone so far get `_<file stem>` (spaces made `_`), then `_2`, `_3`... (`Hat` of `outfit.fbx` -> `Hat_outfit`). One
  `warn-additional-renamed` (info) per name; the Inputs tab shows how many and which. Two files adding the same new bone
  get two bones (`Skirt`, `Skirt_Dress`): only the main armature's names bind. Deterministic, so a re-derive gives the
  same names and the config keeps working
- **what a read changed** (task 061, `model::additional::changes`): deterministic is not stable when the main model
  changes. After every read (not the first) the app compares the merge with the one before it: an additional
  model's mesh, material or added bone whose merged name changed (a clash that went away or appeared:
  `warn-read-renamed`, info), bones that were the main armature's and are now added (`warn-read-bones-now-added`,
  warning: what was set on the main bone no longer moves them) or the other way round
  (`warn-read-bones-now-matched`, info). A shared bone that now maps to another main bone is no rename: settings on
  it are the main bone's. The settings follow a rename (doc/config/basics.md, names); these messages come first in the list
- **the merged model**: the main model's meshes, materials and bones first, then each file's in input order; added
  bones are listed in `armature.addedBones` (bone -> file), which the humanoid mapping leaves out. From there on the
  meshes are ordinary meshes: shape key rules, toggles, PhysBones, textures, decimation and copies, variants, the
  rank, both packages
- **export**: before picking, `avipack_additional.load_all` brings each file into the open scene (FBX / glTF through
  the importers, a `.blend` by appending the scene derive read; nothing is saved, the files are only read). Every
  object and material already there is renamed out of the way during the import, so the file's own names come in
  unchanged and can be looked up, then they take their merged names; other objects of the file get
  `avipack_extra_<n>_<name>`. The modifiers are applied with the file's own armature kept; normalising bakes every
  transform (the turn-around of a backwards model included) into the files' meshes and armatures like the main
  model's, then `bind` adds the bones to the main armature in edit mode, renames the meshes' vertex groups to the merged
  bone names, points their armature modifiers at the main armature (or gives full weight to a bone) and removes the
  files' armatures. Decimation, the UV discard layer, the FBX / GLB and the re-import check then see one model
- **bones named differently** (task 044, `model::additional::match_bones`; reworked in task 055, see below): for a
  piece that follows the armature, bones are matched **by name first**; each bone left over is then matched **through
  the humanoid mapping**: both
  the main armature and the piece's armature go through the same name rules as the Unity humanoid
  (`unity::meta::humanoid_bones`, the bones that map even when the rig as a whole doesn't, so a shirt's partial rig
  counts), and a piece bone and a main bone that map to the same human bone (or finger metacarpal) are one bone
  (`J_Bip_C_Hips`, `Hips` and `pelvis` are all the hips). A main bone is matched at most once: one already taken by
  a same-named bone is not matched again, and there are no fuzzy names (positions only as the last step and for
  incomplete legs, task 055 below). The pairs are in `additionalModels[].humanoidBones` (and in `bones` like a name match); one
  `warn-additional-bones-humanoid` (info) lists them. A piece bone the humanoid mapping recognises but that finds no
  partner (the main rig has no such bone, e.g. toes, or it is taken) is added like any other unmatched bone, with
  `warn-additional-bones-unmatched` (warning: it only moves with the bones above it). Offsets are checked for the
  humanoid pairs too. A parented piece never matches this way (its bones are added, only a root named like the
  bone it is attached to is that bone, task 055). The export needs nothing new:
  `bind` already renames the vertex groups through `bones` (`J_Bip_C_Chest` -> `Chest`); a group already named like
  the target gets the weights added. Decided over a user-edited bone map: the humanoid names cover the common rigs
  (VRM, Mixamo, Unreal, Rigify, MMD), and a map can still be added later on top
- **one skeleton, children follow** (task 055, found with the bee: its jeans, `KB Clothing.fbx`, made for the same
  base, had their legs named `Right_leg` > `Left_knee` > `Left_Foot` > `Toe_End.L` and leaf `Hip_R` / `Hip_L`; the
  `hip` alias made `Hip_R` the upper leg, the knee and foot then failed the hierarchy check, so the jeans' legs were
  **added as a second leg chain** under the hips, which no IK drives: the bee's Resonite output had
  `Hips/Right_leg/Left_knee/Left_Foot/Toe_End.L` next to `Hips/UpperLeg.R`, the jeans weighted to the copy). Now
  `match_bones` walks the piece's bones **parents first** and each main bone is matched at most once:
  1. **by name**, only if the main bone of that name lies below the main bone the piece bone's parent became (a root,
     or a bone below an added one, takes the name anywhere): a `Toe_C.L` under the piece's right foot is not the main
     left toe
  2. **through the humanoid mapping** of both armatures (a main bone another piece bone has by name is left to it)
  3. **by place**: a child of the main bone the parent became whose head is within 1 cm (after the user's offset) is
     that bone (`Hip_R` -> `Hip.R<NoIK>`, the misnamed toes -> the toes of the right side). Kept to direct children
     of the matched parent and 1 cm, so a skirt or hair bone is only taken when a main bone sits exactly there. The
     pairs are in `additionalModels[].placedBones` (also in `bones`), listed by `warn-additional-bones-placed` (info)
  4. anything else is **added below the main bone its parent became**, so it follows it, keeping its rest place

  The humanoid mapping used for matching (`humanoid_bones`, not the Unity / Resonite one) takes a **leg the names
  leave incomplete** (upper leg, lower leg and foot not all mapped on that side) **from the rig's shape**: of the
  hips' children on that side (`<NoIK>` bones skipped through; the side from the x of the bones the names did map,
  +X = left when none), the one whose bones reach lowest, and down from it the path to its lowest bone: upper leg,
  lower leg, foot, toes. Only with a path of three bones or more going down and none of its bones mapped elsewhere; a
  rig whose names give whole legs, or a pair of shorts with only thighs, is unchanged. Arms are not done (names of
  arms were right in every rig seen so far). Decided over matching every bone by position: the humanoid set stays the
  way bones are paired (clothing for another body still binds, with the offset warning), positions only break ties
  the names can't. With the bee the jeans now add no bone; the export has one armature (238 -> 229 bones) whose hips
  hold only the main legs and the tail's chain
- **offset** (task 050): the user can move each additional model, `[x, y, z]` metres in Blender's world axes (Z
  up, the character facing -Y), stored in `inputs.json` and copied to `additionalModels[].offset`. The derive reads
  the file unmoved (its wireframe too); the merge adds the offset to the file's bone heads (an added bone's head, the
  1 cm shared-bone check, so moving a piece onto the body clears `warn-additional-bones-offset`); the export's
  `avipack_additional.load_one` moves the file's top-level objects by it (divided by the scene's unit scale; the view
  layer is updated first, as an appended `.blend`'s world matrices are stale until then), before normalise bakes the
  transforms, so meshes and bones move together; the material preview draws the piece moved. Rotation and scale are
  not offered
- changing an additional model's file (task 045): the entry keeps its mode, bone and place, its record gets the new
  path with no hash, so the next derive reads the new file in Blender and merges every file again (the others are
  reused while unchanged). Its meshes, materials and bones take their merged names from the new file (a clash is
  renamed with the new file's name). The config is not changed, as when the main model is replaced: settings for
  names the new file doesn't have stay; those of meshes and shape keys are shown as no longer in the model, with their
  remove buttons, those of materials are kept unlisted (task 073); settings for
  names it has too (a new version of the same piece) keep working
- not done: a user-edited bone map, fitting a piece made for another body (beyond moving it, task 050), dropping a file as an additional model (a dropped model replaces the main one; additional models are added with "Add models…")
- test: `crates/core/tests/blender_additional.rs` (the test humanoid, a clothing FBX with two skirt bones, a
  VRM-named `J_Bip_C_Chest` matched to `Chest` through the humanoid mapping and a clashing `Hat`, a hair `.blend` with its own rotated rig and a bone-parented clip,
  jeans with the bee's misnamed legs weighted to the main legs, a tail rigged from its own `Hips` parented to the hips:
  the merge, the default rules, the export's weights, bones and bounds, both packages, the inputs untouched, a mode
  change merged without Blender)
