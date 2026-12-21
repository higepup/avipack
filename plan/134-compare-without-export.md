# 134 ResoniteLink: compare from the read data, no Blender export
status: done
depends: 124, 132

## goal
Asked for by the user (2026-12-21): the Compare button runs a Blender export first ("Exporting the model in Blender
for the comparison…"), which shouldn't be needed. The project's expected tree is built from what the read already
has (`derived.json` and what the derive adds for it) through a **stand-in model**: a `glb::Model` with the names,
hierarchy, material slots, shape keys and bone rest transforms the export's GLB would have, but no geometry, so
Compare starts at once.

## what the tree reads from the GLB (found here)
`resonite::build` reads from the `glb::Model`: the nodes that are joints or their ancestors (name, children, TRS),
and per mesh object its name, the material of each primitive, its joints and its morph target names; the MeshX
itself only for the `StaticMesh.URL` (the hash of the encoded mesh). Everything else comes from the config and the
derived data. What Blender's glTF exporter does with the export's settings (seen on test scenes, Blender 5.x):
- the armature node holds the meshes, sorted by name (case-insensitive, not natural: `Body10` before `body2`),
  then the root bones; bones keep Blender's order (each bone's children in creation order)
- one skin per armature; its joints are every bone, depth first (parents before children); every skinned mesh
  uses that skin. A mesh is skinned when the export skins it (deformed by the main armature, or held by a bone)
- a bone node's rest transform is Blender's bone-local one (`Y` along the bone); only a root bone gets the axis
  change (`(x, y, z)` -> `(x, z, -y)`)
- one primitive per material slot that has faces after the modifiers, in slot order (two slots with the same
  material stay two; faces of an empty slot or a mesh without slots: a primitive without a material; an unused
  slot: none)
- morph targets: every shape key except the reference and keys relative to themselves, and **no muted keys**
- a skinned vertex without any weight adds a `neutral_bone` joint (last, a child of the armature, rotated -90°
  about X) to the one skin, so every skinned mesh gets it

## scope
- in: core `resonite::stand_in`: the stand-in `glb::Model` from the derived data and the config (the export's mesh
  list: derive's pick minus the excluded meshes, plus the decimated clones from `decimate::plan`, which copy their
  source; baked shape keys left out; the turn-around of a model facing +Y), and the expected tree from it
- in: what the read must add for it, in `derived.json` (small; the preview file stays as it is): per bone its
  exact rest rotation after normalising (`rest`, a quaternion; the derived `axes` are rounded and lose the roll
  of a non-uniformly scaled armature), on the armature whether the export turns the model around, per mesh what
  the export's GLB makes of it (skinned, the material slots with faces after the modifiers, the morph target
  names, whether a skinned vertex has no weight). Missing = read before: such a model is read again on the next
  plain read (like an old preview file), and the link says "Read files again" meanwhile. The schema follows
- in: additional models: their meshes are skinned by the merge's binding (deformed, held by a bone or given full
  weight); their added bones keep the piece's rest rotation (carried by the merge)
- in: remove the link's own Blender export and repack (`<project cache>/link`; an old folder is deleted).
  Textures stay out of the comparison: the materials take their shader and texture slots from the repack
  **plan** (no files are written or read), so texture references, the `Assets/Textures` slots and what depends on
  a texture's pixels (blend mode from alpha) are not compared until a textures module needs them
- in: the UI: the Compare box no longer says it exports; when the read data is missing or from an older read it
  says "Read files again" (warning colour)
- in: a test that, for the Blender test models (the export test's rigged `.blend` with bone-parented, plain-child,
  hidden and excluded meshes, a decimated and an exact clone, a muted key, the same model as FBX and glTF, a model
  facing +Y, a scene with unweighted vertices, same-material and empty slots), the stand-in's expected tree equals
  the real export's key for key, values included (floats within 1e-4); geometry-only members excluded and listed
  below
- out: comparing mesh geometry (ResoniteLink can't read it); textures (see above)

## done when
- Compare builds the tree without Blender; the link's export, repack and `ProjectSource` / `BlenderSource` are gone
- the equality test passes; the excluded members are listed in this file and in doc/resonite_link.md
- docs: doc/resonite_link.md (the project's side), doc/resonite_link/compare_sync.md, doc/config/basics.md
  (derived data), doc/generation/model_file.md (what is derived), doc/storage.md (no `link/` folder)
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`

## spec
- [resonite_link.md](../doc/resonite_link.md) "the project's side", "modules";
  [compare_sync.md](../doc/resonite_link/compare_sync.md) "the comparison"
- [generation/model_file.md](../doc/generation/model_file.md) "blender -> model file" (export, normalise, GLB),
  "we derive information from blender"; [generation/material_preview.md](../doc/generation/material_preview.md)
  "reuse"
- [config/basics.md](../doc/config/basics.md) (derived data, schema)

## result (2026-12-21)
- **stand-in approach**: a `glb::Model` (core `resonite::stand_in::model`), so the writer's `build` / `build_avatar`
  / `expected` run unchanged; `stand_in::Project` bundles it with the derived data (assignments applied) and the
  repack plan as a repack without files. The app's `project.rs` builds it on a thread (milliseconds); the
  `ProjectSource` / `BlenderSource` / `GlbSource` seam, the export fingerprint and the `<project cache>/link`
  export and repack are gone (an old `link/` folder is deleted). UI tests with made-up derived data give a GLB
  instead (`Comparison::use_glb`)
- **read data**: `model.glb` in `derived.json` (`GlbShape`: `turned`, `rest`, `meshes` with `skinned`, `slots`,
  `targets`, `unweighted`), written by `derive.py`, merged for additional models by `model::additional::merge`.
  The preview file is unchanged; instead a model without `glb` counts as not reusable (plain read, "read again"
  plan), so old caches are read again. Schema updated
- **bone rotations**: derive transforms a copy of the armature data by the armature's world matrix as the export
  does and reads each bone's `matrix_local` as a quaternion (7 digits); the stand-in applies the turn-around, makes
  child rotations relative to the parent and gives root bones the Y-up axis change, then the GLB reader's X mirror
- **textures**: out of the comparison; shaders and texture slots from the repack plan, no file read or written
- **clones**: from `decimate::plan(..).exported` (the export's own list), each with its source's GLB shape; baked
  keys removed from the source and its clones
- **equality test**: `crates/core/tests/resonite_stand_in.rs` (rigged `.blend` / FBX / GLB, backwards, the new
  `make_stand_in_model.py` scene) and the additional models' export in `blender_additional.rs`: equal key for key
  and value for value. **Excluded**: `StaticMesh.URL` (geometry hash) only; textures don't occur in these models
  (left out by design, above). A rotation counts as equal to its negation: half turns (leg bones pointing down) came
  out as `q` from Blender and `-q` from the stand-in with `w` = 0, both the same rotation; the comparison's
  `same_value` now treats `floatQ` that way too (link test), so a bone's Rotation compares right whichever sign
- **Compare start**: before, a headless Blender export plus a repack (0.7 to 0.9 s on the tiny test models in a
  debug build, tens of seconds on a real avatar with textures); after, the stand-in's tree in 2 to 8 ms for those
  models and 43 ms for the humanoid with four additional models (debug build)
