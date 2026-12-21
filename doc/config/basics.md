# data model: files, conventions, names, list order
Part of the config docs; index: [config.md](../config.md).

Types in `avipack-core`: `config` (`avatar.json`, the user's decisions) and `derived` (`derived.json`, what was read from the inputs). The JSON schemas in `schema/` are generated from the types; a test fails when they are out of date (`UPDATE_SCHEMA=1 cargo test -p avipack-core --test integration model::` rewrites them).

Choices made where the docs left things open (change freely, the schema follows the types):
- both files carry `formatVersion` (now 1); a file from a newer app is refused, older versions get migrated in `versioned.rs` once a version 2 exists
- JSON keys are camelCase, also the fields of tagged enum variants (`onValue`, `offValue`, `uvDiscard`); enums with data are tagged with `"type"`
- every config field has a default, so a hand-edited `avatar.json` may leave fields out; unknown config fields are an error (typos are not ignored). `derived.json` ignores unknown fields and unknown enum values (`renderMethod` -> `unknown`)
- meshes, materials, shape keys and bones are referenced by name; maps keyed by name use JSON objects (sorted)

## additional models in derived.json
- **additional models** (task 043, generation/additional_models.md): `derived.json` keeps the merged model in `model` (what every
  part of the app reads), the main model alone in `mainModel` and per file `additionalModels` (path, mode, bone, the
  bone it was attached to, the scene read, what Blender read with the file's names, its warnings and the name mapping
  of meshes, materials and bones, the bones it added, `placedBones` (bones matched by place, task 055) and
  `humanoidBones`: the bones matched through the humanoid
  mapping rather than by name, task 044, left out when empty). `armature.addedBones` lists the bones the files added (bone ->
  file), which the humanoid mapping leaves out. All three are left out without additional models, so files from before
  read unchanged and no migration is needed. The config refers to the merged names

## names
- **names** (task 061, `config::NameKind`, `AvatarConfig::names` / `rename`): settings are stored under model
  names. Meshes: `excludedMeshes`, `shapeKeys[].mesh`, every toggle action's `mesh`, `decimation` keys, `clones[].source`,
  `variants[].removed` and `resonite.firstPerson` keys (the last two also hold copies' own names, which are not
  model names); materials: material swap actions' `material`, `textures.assignments` and `resonite.materialShaders`
  keys; bones: `physbones.chains[].rootBone` / `ignoredBones` and `physbones.colliders[].bone`. After a read that
  renamed an additional model's mesh, material or bone (generation/additional_models.md, what a read changed) every setting under the
  old name moves to the new one and is saved (`warn-read-settings-moved`), when the old name is gone from the model
  and no setting uses the new one yet; otherwise nothing moves (two things would end up under one name), and when settings already use the new name they now apply to the renamed thing: `warn-read-settings-taken` says so. Settings
  that name something the read took away are listed (`warn-read-settings-orphaned`) and show as no longer in the
  model as before. A mesh renamed in the user's own model is not guessed: it is one gone and one new

## the GLB's shape in derived.json
- **`model.glb`** (task 134, `derived::GlbShape`): what the export's Resonite GLB makes of the model, so the live
  comparison builds the package tree without exporting (doc/resonite_link.md, the project's side): `turned` (the
  export turns the model around: it faces +Y), `rest` (bone -> its rest rotation once the armature's transform is
  baked in, a quaternion `x, y, z, w` in Blender axes, without the turn; exact, unlike the rounded `axes`, also for
  an unevenly scaled armature) and `meshes` (object name -> `skinned`, `slots`: the material slots with faces after
  the modifiers, `targets`: the morph target names, `unweighted`: a vertex of its faces without any bone weight).
  The derive script writes it (doc/generation/model_file.md, what is derived); each additional model has its own,
  and the merge makes the merged model's (meshes renamed, the binding's skinning, added bones with the piece's
  rest). Left out of files from before: such a model is read again on the next read, and is "stale" for the link
  until then. Decided over the preview file: a few hundred bytes of structure, needed without the preview's
  megabytes, and kept with the model data it belongs to

## derived warnings
- derived warnings hold a Fluent key, its arguments and the thing they are about, never display text

## list order
- **list order** (`listOrder`, 2026-12-01): the order the editors list `toggles`, `variants`, `physbones.chains` and
  `physbones.colliders` in, as positions in those lists (`{"chains": [1, 0, 2]}`; doc/ui/shell.md, lists). Display only:
  reordering never changes the lists themselves, because the writers read them in stored order and that order is
  output: the VRCFury / Resonite menu order of toggles, the order of PhysBone / collider components on a bone and
  of the prefab's component lists, which of several left-out toggles bakes a shared shape key (first in config
  order), the order variants are written in. Keeping a separate display order means moving an entry changes no
  package (tests `the_list_order_changes_nothing` for the Unity prefabs and Resonite packages). The field is left out
  of `avatar.json` while every list is in stored order (also after moving an entry back), so files from before load
  unchanged; positions out of range or repeated (a hand edit) are skipped and entries not named follow in stored
  order (`ListOrder::resolve`). Deleting an entry closes the gap (`ListOrder::removed`); new entries go last; "Reset
  avatar setup…" drops it with the lists it ordered. Setting the menu order on purpose would be a separate feature
