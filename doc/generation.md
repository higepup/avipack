# generation process
## blender -> model file
- every model input (.blend, FBX, glTF, GLB) goes through headless blender, which writes the output FBX
- what gets exported is picked automatically; the user can exclude meshes in the UI:
    - the main armature (if there are several: the one deforming the most vertices / with a humanoid bone set)
    - every mesh deformed by it or parented to it, **including hidden ones** (hidden outfit parts are toggles)
    - not exported: meshes unrelated to the main armature, widget / bone-shape objects (e.g. glTF's `Icosphere` in `glTF_not_exported`), cameras, lights, empties without children
    - derive (`avipack_core::model`, `scripts/blender/derive.py`, task 005): only the active scene's objects are read (a notice when the blend has several scenes). "Deformed by" = an armature modifier pointing at it, or the legacy armature parent type; "parented to" = the armature anywhere up the parent chain (also bone parents). Main armature: most vertices deformed, then most humanoid-looking bone names, then the first. No armature at all: every mesh is exported (warning). Helpers: objects in a `glTF_not_exported` collection and bone custom shapes. Every object not exported is listed in `skippedObjects` with its reason; empties are listed as not exportable even with children (their transforms are applied at export, 006)
    - collections (task 071, `avipack_core::model::collections`, `collection_tree` in `derive.py`), `.blend` only: derive
      reports the active scene's collection tree (`model.collections`: name, parent, meshes and armatures directly in
      it, excluded in the view layer, whether it was read), parents first, a collection linked under several parents
      listed once under the first. An object is read when it sits directly in the scene's own collection or in at
      least one read collection; a collection is read when it is picked and its parents are. Picked = the user's
      override in `inputs.json` (`collections`), else every collection not **excluded** in the view layer (the
      outliner's checkbox; hidden ones stay picked: hidden outfit parts are toggles). What is not read is gone for
      derive, the material preview and the export (which only exports what derive read), listed in `skippedObjects`
      as `collectionNotPicked`; the main armature is chosen among the read ones, and a read mesh deformed by an
      armature left out gets `warn-blender-armature-not-read` and is treated as if it had no armature. A model whose
      stored tree was read with other picks than the inputs have now is read again (also by "Read again", which can't
      keep it); after a read, overrides naming a collection the file no longer has are dropped
      (`warn-collections-gone`, info). Each additional model has its own picks. FBX / glTF / GLB report no tree.
      Decided: the user's choice is stored as overrides only, so a collection added to the file later follows the
      default; picking a scene or single objects is not offered
    - vertex and triangle counts are of the mesh without its modifiers (the export, 006, reports the counts after them); triangles from Blender's loop triangulation
    - shape keys: a key whose name starts with three or more `-` or `=` is a section separator; the section is its name without the dashes (none when nothing is left). "Moves vertices" compares against the reference (basis) key with a tolerance of 1e-6
    - bone heads: rest pose, world space (the armature's object transform and the scene's unit scale applied, so metres), Blender axes
    - bone axes (task 081, `Bone::axes`): each bone's rest X and Y (Y along the bone; Z = X × Y), in the same space as the heads, unit length; the PhysBones preview places a collider's offset and a capsule's axis by them. Data from before has none (the preview says to read the files again)
    - materials: double-sided = no backface culling; render method from `surface_render_method`. FBX stores neither, so FBX materials are single-sided with an unknown method and a notice; glTF's `doubleSided` / `alphaMode` come through the importer
    - Blender 5.1's FBX importer fails on any FBX with a light (it sets `light.cycles.cast_shadow`, which Cycles no longer has); the derive script registers that property as a dummy before importing
    - an FBX's objects are read in name order: Blender's FBX importer links an armature's meshes from a Python set (`collect_armature_meshes`), so their scene order follows memory addresses and can change between runs (found in task 049: an unrelated change to the derive script turned the outfit's `Hat, Shirt, Skirt` into `Skirt, Hat, Shirt` in most runs). glTF and `.blend` keep the scene's order
    - without Unity the Unity project is not hashed or read (no notice either); its earlier `inputs.json` record is kept. The Painter export has no target-specific maps (one set for every target, packing is task 013), so nothing there depends on the targets
    - unchanged model (same hash in `inputs.json` and a model in the previous `derived.json`): Blender is not run, the earlier model data and `warn-blender-*` warnings are kept. Texture inputs and the Unity project are read again every time (no tool needed). An unchanged `.spp` (same hash) whose earlier export is still complete in the cache keeps its texture sets and warnings, so Painter is not started for it
    - one input read again (task 060, `derive::Request::only`): the inputs named are read whatever their hash (their earlier record is left out of the reuse checks); every other input keeps its earlier data, warnings and `inputs.json` record (the old hash, so the next plain read still sees a change and reads it), when the earlier result has what its reuse needs (the checks above without the hash: same app version, the model's material preview, a `.spp`'s export in the cache, the same loose texture inputs, the Unity data). Loose texture files and folders go together: one named reads them all. An input that can't be kept is read too, with `warn-read-too` (info). What combines the inputs runs every time, as on a plain read: the additional models are merged again from the main model alone (`main_model`, never last time's merged model), so re-reading the main model updates their bone matching, added bones and clash renames without reading their files again; texture assignment runs again
- modifiers are applied **with shape keys kept** (blender's FBX exporter can't do both): a script applies each modifier on a copy per shape key and writes the keys back (same names and order); armature modifiers stay as skinning
- the model is normalised before export: transforms applied (location/rotation/scale), metres, one fixed FBX axis setting for Unity (Y up) and the same for Resonite, armature at the origin
- export (`avipack_core::model::export`, `scripts/blender/export.py`, task 006), all in memory on the loaded input, never saved:
    - exported: derive's armature and meshes (`derived.json`) minus `excludedMeshes`; nothing is picked again. Hidden meshes are made visible (they are exported, the prefab / package hides them)
    - modifiers first, in each object's own space (a Mirror mirrors at the object's origin): every modifier enabled **in the viewport** is applied, in stack order (an armature modifier's position in the stack is ignored); disabled ones are dropped (info `warn-export-modifier-disabled`), so are armature modifiers of other armatures. Each shape key is evaluated through the modifiers with Blender's shape-key pin (the key's own shape, at full strength) and written back with its name, order, relative key, range, value, mute and vertex group. A modifier that gives a different vertex count for some key (Weld, Decimate...) can't keep the keys: it is left out with an error `warn-export-modifier-topology`
    - baked shape keys (task 086, `bakeKeys`: `AvatarConfig::baked_keys`), right after the modifiers: each key is mixed into its mesh at its value and removed. Every other key block (the basis too) moves by value x (key - its relative key), so the other keys keep their shapes; a key relative to the baked one is made relative to that key's relative key. The mesh's vertices follow the basis. Before normalising and decimation, so clones are made from the baked mesh. A mesh with absolute shape keys (Relative off) is not baked (info `warn-export-bake-absolute`; the re-import check then reports its key as an extra)
    - normalise: rest pose; every object's world transform (parents, empties in between, bone parents, constraints, the scene's unit scale) is baked into its mesh / armature data, so every object has an identity transform and the units are metres. Meshes become children of the armature (object parent). A mesh held by a bone (bone parent, also through empties) is skinned to that bone with full weight instead (info `warn-export-bone-parent`), so it follows the bone in Unity and Resonite; a mesh parented to the armature object without skinning stays a plain child. Negative scale flips the normals back. Object animation and constraints are dropped. A character facing +Y (its left-side bones, by name: `.L`, `_L`, `Left...`, at -X on average) is turned 180 degrees about Z to face -Y, like Resonite's importer detects a model facing the wrong way (info `warn-export-turned-around`; the input is not changed). Linked duplicates get their own mesh copy, named after the object
    - decimation (007) and the UV discard layer (008) run after normalising, on the prepared meshes (`decimate`, `uv_discard` in the script), decimation first
    - UV discard layer (`avipack_core::model::uv_discard`, `scripts/blender/avipack_uv_discard.py`, task 008), Unity FBX only (Resonite has no tile discard, mapping.md):
        - which keys: every shape key action of `toggles` with `uvDiscard`, in order (a toggle on a single shape key is one of them), each once per mesh; a key not on the mesh, a separator or a key that moves nothing gets a warning and no tile. Clones of a mesh get the same tiles
        - tiles: worked out in Rust (`plan`), recomputed from `derived.json` + `avatar.json` whenever needed and never stored (it can't go stale when a toggle changes); task 018 calls `plan` for the Poiyomi tile discard settings. Key `i` of a mesh gets tile `i + 1` of Poiyomi's 4 x 4 grid (row `(i + 1) / 4`, column `(i + 1) % 4`); tile (0, 0) is never discarded, so at most 15 keys per mesh (the rest: warning, not hidden this way)
        - the layer `UVDiscard` is added last (a `UVDiscard` layer the source already has is reused and overwritten), so its UV channel is its index; Poiyomi reads UV0-UV3, a higher channel is an error. A mesh with no UV map of its own gets a warning (`warn-uv-discard-no-uv`): the layer becomes UV0, which its textures read too, so they sample one texel per face (found in the 019 upload check: the test model had no UVs and its cut-out texture flickered). The active and render UV layers stay as they were
        - faces, on the final mesh in Blender: a face belongs to a key when the key moves every vertex of the face (against the reference key, tolerance 1e-5); a face moved by several keys goes to the key with the fewest faces (the first on a tie); every other face sits in tile (0, 0). Every corner gets the tile's centre
        - order: after decimation, so the faces are the final ones (assigning first would let the collapse interpolate UVs across tile borders). Decimation keeps the shape keys, so membership is just worked out again on the decimated faces; faces a collapse makes only partly moved show up in the partial count
        - statistics as warnings (`warn-uv-discard-*`, `locales/en/model.ftl`): per key the faces in its tile (info) or none (warning), faces moved by several keys and the key they went to (info), faces only partly moved (info: they stay visible)
        - the GLB is written after the layer is removed again (only when the export added it); the re-import check expects `UVDiscard` in the FBX and compares its faces per tile with the prepared scene (`warn-export-uv-discard`)
    - Unity: FBX in the project cache (`<cache>/export/<avatar>.fbx`): selected armature + meshes, `-Z` forward / `Y` up, unit scale applied with `FBX_SCALE_ALL` (Unity imports at scale 1, the `.meta` keeps file scale), no "apply transform" (`bake_space_transform` is experimental and known to break armatures, so Unity shows the usual -90° X on the root objects), every bone (PhysBones may use non-deform bones), no leaf bones, no animation, texture paths stripped, smoothing per face, quads kept
    - Resonite: GLB from the same prepared scene (`<cache>/export/<avatar>.glb`): Y up, skins, morph targets with normals and their names (`targetNames`), materials by name without images, no animation. Task 022 builds the MeshX from it (glTF is easier to read in Rust than FBX, and has the same meshes, keys and bones). Vertex colours: each mesh's render colour attribute (its active one when none is set as render) as `COLOR_0`, whether or not a material's node tree uses it (`export_vertex_color="ACTIVE"`; Blender's default only writes colours a material reads, which dropped them for Resonite); `COLOR_0` is linear (glTF's rule: float colour attributes as stored, byte ones converted from sRGB), and a mesh without a colour attribute gets none
    - the prepared armature is reported with its object matrix and every bone's rest matrix (`ExportedArmature::rest`, Blender's `matrix_local`), from which the Unity `.meta` writes the humanoid's rest pose (app_control.md, import settings)
    - re-import check: each file is imported on an empty scene; the app compares with `derived.json` the meshes, shape key names and order, UV layers (names for FBX, count for glTF), material slots (empty slots left out: neither format keeps them) and bones (names, parents); and with the prepared scene the triangles, world bounds (1 mm tolerance), how many vertices each key moves (glTF: whether it moves any vertex of a face, since glTF drops loose vertices: a key that moves only loose ones moves nothing in the GLB) and identity transforms. Blender's glTF importer makes a second material (`Skin.001`) for a glTF material that a primitive with vertex colours uses: the check reports it under the GLB's own name. The `neutral_bone` Blender's glTF exporter adds for vertices without weights is not counted as a bone difference. Differences are error warnings `warn-export-*` (`locales/en/model.ftl`)
- decimation and decimated clones happen in blender, for every input type
- config determines:
    - which meshes to decimate and how much
- must preserve blendshapes when decimating (same names and order as the source mesh)
- decimation (`avipack_core::model::decimate`, `scripts/blender/avipack_decimate.py`, task 007), after normalising, before the UV discard layer:
    - plan (Rust): `decimation` ratios in (0, 1] on exported meshes; 1 does nothing. A ratio outside that (`warn-export-decimation-ratio`) or on a mesh that isn't exported (`warn-export-decimation-mesh`) is not used. A clone needs an exported source (`warn-export-clone-source`) and a name that is not empty, has no spaces at the ends and is not a mesh of the model or an earlier clone (`warn-export-clone-name`); otherwise it is not made. A clone with an invalid ratio is made as an exact copy. All warnings, not errors
    - clones are copies of the prepared, **undecimated** source (own mesh data named after the clone, same armature modifier, vertex groups, material slots, parent), made first and exported after the meshes in config order, as separate meshes in the FBX and the GLB under the config's name (stable names, so Unity fileIDs stay the same). An object of the input that is not exported and has the clone's name is renamed in memory. The files hold every clone; that a clone is off in the base avatar (unless `enabled`) is up to the prefab (019) and the Resonite package (023)
    - collapse decimation in edit mode (`bpy.ops.mesh.decimate`), not the Decimate modifier: in edit mode the shape keys are vertex layers of the BMesh, so each collapse interpolates them like vertex groups and UVs. The keys keep names, order and settings and move the same region (a vertex merged from moved and unmoved ones moves partly); the collapse follows the reference shape. Ratio = share of triangles kept (Blender's collapse ratio); no symmetry, no vertex-group weighting
    - before collapsing, boundary vertices that coincide in the reference shape **and every shape key** are welded (glTF and some FBX files split vertices at seams and sharp edges; the collapse would tear those open). Vertices that only touch in the reference shape (lips) and vertices inside a surface (duplicated double-sided shells) stay apart, and no weld that would remove a face is done. After collapsing, vertices and edges without a face are removed (FBX would keep them, glTF drops them)
    - triangle counts before (after the modifiers) and after for every decimated mesh and every clone: `Outcome::decimation`, stored as `decimation` in `derived.json` (`MeshDecimation`); the re-import check compares each clone with its source's derived data (shape keys, UV layers, materials)
- targets (doc/config.md): the export writes only the files of the targets that are on (`export::Target::for_config`); the UV discard layer only with Unity
## additional models (task 043)
More model files (.blend, FBX, glTF, GLB) merged into the main model, so clothing or hair kept in its own file is part
of the avatar. Code: `avipack_core::model::additional` (`merge`, pure Rust), `scripts/blender/avipack_additional.py`
(the export's part); inputs in `inputs.json` (storage.md), the result in `derived.json` (config.md, data model).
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
  it are the main bone's. The settings follow a rename (config.md, names); these messages come first in the list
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

## material preview (task 049)
The Textures part shows the faces each material is on as a wireframe (ui.md, material preview), so a material
without a telling name can be recognised. The geometry comes from the derive step, not the export.
- **source**: the derive script (`derive.py`, module `avipack_wireframe.py`) writes it last, after the model data, for
  the meshes picked for export: each object's evaluated mesh with its modifiers **except armatures**, every armature in its rest position (a mirrored
  half shows whole, rest pose; the basis shape, no shape key mixed in), world space, metres (scene unit scale), Blender
  axes (Z up, front at -Y). Per material: the unique edges of the faces using its slot (quads stay quads, faces of
  empty slots are left out; a slot index past the last slot counts as the last, like Blender), the vertices they use,
  every mesh with the material together. Numpy, vectorised (a 100k-face model takes well under a second); without
  numpy an empty file is written and the derive goes on
- **size**: a material with more than 250 000 edges (`wireframe::MAX_EDGES`) keeps 250 000, evenly spread over its
  list (a sample, not a decimation). Until format version 8 the cap was 30 000; raised 2026-12-19 because the Bones
  preview draws the model whole as its subject (with the weight paint) and the 30 000 looked scattered on a dense
  body. The other views draw the whole model faintly as context, thinned to 20 000 edges (`CONTEXT_EDGES`)
- **surface** (task 051, the textured preview): per material also its faces as triangles (Blender's loop
  triangles) with the render UV map (the one marked for rendering, else the first; none = UV 0, 0): one vertex per
  face corner used, so UV seams stay apart. A material with more than 60 000 triangles (`wireframe::MAX_TRIANGLES`)
  is simplified to about 57 000: its objects get a temporary Decimate modifier (collapse; an object with several such
  materials takes the smallest ratio) and are evaluated once more, and only those materials' surfaces are taken from
  that pass (their edges and the other materials stay as read). Only what is still over keeps an even spread.
  Decided 2026-12-16: the even spread alone left holes all over a dense body (the background showed through as
  black triangles). Format version 4 (the layout of 3) marks these files, so older ones are read again
- **meshes** (task 062, the mesh preview on the Meshes & variants page): per material also which object each
  stretch of its edges and triangles comes from, in order (`MeshPart`: object name, where its edges and triangles
  end after the thinning; the even spread keeps the order, so each stretch is the picks inside it). The merge renames
  an additional model's clashing mesh names (`AdditionalModel::meshes`) as it does its materials.
  `ModelWireframe::meshes` picks the meshes asked for out of every material. A file before version 3 has none: a
  material then counts as on every mesh that has it in a slot (right unless meshes share it), until the next derive
  reads the model again (`is_current`)
- **decimated** (task 079, the mesh preview's Decimated switch): the app simplifies a mesh's preview faces to its
  ratio itself (`wireframe::decimated`, meshoptimizer's quadric edge collapse through the `meshopt` crate), every
  material of the mesh together; face corners at the same place with the same UV and material are welded first, so
  UV seams and material borders stay seams; the result is triangles, the edges are theirs (welded by place, a seam
  draws one line), thinned to `MAX_EDGES`. Decided against running Blender's collapse for the preview: a Blender
  start per ratio tried takes seconds, the app's simplification milliseconds. Its triangles are like Blender's, not
  the same; a material over `MAX_TRIANGLES` is simplified from the preview's already simplified faces
- **shape keys** (task 103, the toggle preview on the Toggles page): format version 5 adds, after the materials, each
  picked mesh with shape keys (`wireframe::KeyMesh`): its own vertices (the mesh data, **no modifiers**, so a
  mirrored half shows as a half), world space in the rest pose (the object's evaluated world matrix while the
  armatures rest), every one of its edges (decided 2026-12-19: the preview's focused mesh is shown whole; version 5
  kept an even spread of 20 000 and showed it as scattered lines, so format version 6 has them all and a version 5
  file is read again),
  and per key (not the reference key) the vertices it moves and by how much at value 1, against its relative key
  (moves under 1e-6 m left out). Read straight from the key blocks (`foreach_get`), so no evaluation per key: a
  mesh with a hundred keys adds milliseconds. The merge renames and moves an additional model's key meshes as its
  materials. Decided against shaping the material wires: they are thinned and simplified, so their vertices no
  longer match the mesh's. A version 4 file is read again (`is_current`); until then the preview says the shapes
  are missing
- **bone weights** (task 114, the Bones preview's weight paint): format version 7 gives each material, after its
  meshes, its points' bone weights (`wireframe::Weights`): the bone names (vertex groups named after a bone of an
  armature in the scene; other groups are left out) and per point the four largest weights scaled to add up to 255,
  as the targets keep four, normalised. Read from the evaluated mesh (modifiers but the armature, as the edges; a
  mirror's mirrored groups come along), carried through the thinning, the merge (an additional model's bones renamed
  to the main armature's, `AdditionalModel::bones`) and the faint context. A version 6 file is read again
  (`is_current`); until then the preview asks for it
- **dance clips** (task 120, the Bones preview's motion-capture dances; `wireframe::clip`): files in
  `assets/animations/<id>.avclip`, embedded with `include_bytes!` (sources and terms in
  `assets/animations/NOTICE.md`, not the app's MIT license). Format (version 1): `AVCL`, version, fps (30), frame
  count, then per humanoid bone (Hips, Spine, Chest, UpperChest, Neck, Head, shoulders to hands, upper legs to toes;
  stored by its index in `clip::BONES`) its rest head relative to the hips and, for a chain's last bone, the
  direction it points; then per frame the hips' shift (3 `i16`, 1/8192 hips height) and per bone a quaternion as the
  three smallest parts in 15 bits each (6 bytes). About 4 KB a second. A rotation is the bone's **world** turn from
  the source's rest pose, in the rest pose's Blender axes; the shift is in hips heights (the hips' height above the
  feet's joints), centred sideways (the travel over 1.5 s taken out, round the loop, so the dancer stays in view)
  and 0 for standing. **Retargeting** (`clip::pose`): each of the avatar's humanoid bones (`humanoid_bones`, as the
  procedural dances) is first turned by the shortest turn from its rest direction to the source bone's (the
  direction to the next humanoid bone both rigs have, e.g. upper arm to lower arm; a hand, head or toes by its own
  Y axis against the clip's direction, else as its parent was made up), then by the clip's world turn, about its
  head, the head carried by its parent; so an A-pose avatar plays a T-pose capture with its arms where the source's
  were. A bone the clip or the rig lacks goes with its parent; the hips' shift is scaled by the avatar's hips
  height. Not kept: the twist about a bone's own axis when the rest poses' bones are twisted differently, fingers,
  foot contact (feet can slide or float a little on other proportions). **Made** by the dev tool
  `cargo run -p avipack-core --example dance_clips -- <bvh dir>` (`clip::bvh`: BVH read as text, Y up, facing +Z,
  turned into Blender axes; resampled to 30 fps; the 8 to 15 s loop in a part of the file whose end best matches
  its start, the last 0.3 s faded into the frames before the start; turned to face forward on average). The BVH
  files are not in the repo
- **not the export's GLB**: decided against reusing it. The GLB only exists during a build (generation removes its
  cache files), is made only for Resonite, and comes after decimation; the preview is needed right after the first
  derive. An extra Blender run just for the preview would cost seconds on every derive; writing it during derive's
  own run costs little
- **file**: per model input (main and each additional model), `<cache>/preview/<hash>.wire` named by its
  `inputs.json` hash (storage.md, cache), in a small binary format (`avipack_core::model::wireframe`: `AVWF`, version,
  then per material its name, positions as f32 and edges as u32 pairs; version 2 adds the surface: vertices as
  position + UV, 5 x f32, and triangles as 3 x u32; version 3 adds the meshes: per part its name and where its edges
  and triangles end, u32 each; little endian; versions 1 and 2 are still read, without what they lack); not
  in `derived.json` (a
  large model gives megabytes of numbers). Reading checks every count against the file's length and every index
  against the positions
- **reuse**: the file is part of the model's result: an unchanged model (or additional model) whose file is gone
  or of an older version (`wireframe::is_current`, task 051: so the textured view gets its faces)
  (cache cleared) is read in Blender again, like an unchanged `.spp` whose export is gone. After a derive, files of
  inputs that are no longer there (or changed) are deleted (`wireframe::prune`)
- **additional models**: each file's wireframe is read with its materials renamed as the merge renamed them
  (`AdditionalModel::materials`); a piece keeps its place (world space), so it lines up with the main model.
  `wireframe::for_model` puts them together; a material name that comes twice gets both parts
- test: `crates/core/src/model/wireframe/tests.rs` (format, broken files, thinning, merging, framing and the camera),
  `crates/core/tests/blender_derive.rs` (the real script: materials, edge counts, mirror applied, world positions)

## generation (task 026)
Code: `avipack_core::generate` (`outputs`, `run`); the UI runs it as a job (`crates/app/src/generate.rs`).
- `outputs(derived, config)`: the files a run writes, relative to the output folder, before running it: the
  `.unitypackage` (Unity on), one `.resonitepackage` per `resonite::plan` entry (Resonite on), and with
  `textures.output.writeLooseFiles` the export's model files (`<avatar>.fbx` / `.glb`) and the repacking plan's PNGs
  in `Textures/`
- `run`: Blender (settings, else auto-detect), the export (006-008) into the cache, repacking (013) with the user's
  texture overrides, then the Unity package (FBX with its `.meta`: rig, rest pose, name table; Poiyomi materials and
  textures; Base and variant prefabs, 016-019; GUIDs from the Unity project win), the Resonite packages (022/023),
  the loose files. Only the targets that are on. Every file through a temp file and a rename; existing files only
  with `replace`. Cancel between steps (a running Blender is killed, repacking and the Resonite writer stop between
  files). The run's cache files are removed at the end (storage.md)
- the result has every written file with its size, the warnings of the export, repacking and writers (each once),
  and the triangle counts: `decimation` and `exportedMeshes` (every exported mesh and copy, vertices and triangles
  after modifiers and decimation) are saved into `derived.json`, so the performance rank uses the exported counts
  and Statistics shows them against the model's
- test: `crates/core/tests/generate.rs` (the test humanoid with textures: every planned file and nothing else,
  the package contents, decimation, the cache cleaned, the inputs untouched, the refusal to replace, Unity only)

## image gathering
- substance painter files
    - export images from it without any changes
    - determine what material slots they should be assigned to in the target platforms based on the data from blender, or substance textureset-mesh names, or guessing
- texture files
    - determine which material they should be assigned to based on name, if you cant assign it, this needs to be recorded so ui can show it
    - ingest (`avipack_core::textures::ingest`, task 011): files or folders (recursive), PNG, JPG, TGA, TIFF, EXR, PSD (own reader: flattened composite, gray/RGB, 8/16/32-bit, raw or RLE; a 4th RGB channel is read as alpha; PSB, CMYK, Lab, indexed refused)
        - role from the file-name suffix: the last 1-3 words (split at `_ - . space`), joined and lowercased, looked up in a table (`_BaseColor`, `_Base_Color`, `_Albedo`, `_D`, `_N`, `_Normal_DX`, `_MetallicSmoothness`, `_AO`, ...); trailing numbers and sizes (`1001`, `2k`) are skipped
        - files with a role are grouped into a texture set by the rest of the name, case-insensitively (the folder name when the file name is only a suffix, `Eyes/Normal.png`); a second map of a role already in the set, and files with no known role, stay loose files with a warning. Loose files are not sets: the Textures editor offers each one as "Single files" in a material's source dropdown and texture menus, and picking one adds it as a single map (doc/ui.md, built (task 042))
        - colour space: EXR always linear; base colour, emission and unknown files sRGB; everything else linear
        - single-colour maps (alpha included) get an info warning (`warn-texture-empty`) and their colour is recorded (`TextureImage::flat_color`). They are still assigned and used as that colour (task 104), unless the colour changes nothing for the map's role (`TextureImage::usable`): a flat normal map (128, 128, 255), a black emission map and a white occlusion map are left out. Decided 2026-12-19: a single colour is a real value (a plain near-black suit's base colour, a full-on or full-off mask, Painter's constant metallic or smoothness); dropping it lost it on the avatar. Files read before the colour was recorded count as used until read again; EXR values above 1 get a warning
        - in folders, hidden files, `Thumbs.db`, `desktop.ini` and Unity `.meta` files are skipped silently; any other non-image file gets an info warning (a warning when given directly)
- height maps are left out of the whole pipeline for now (decided 2026-12-12: the detail is nearly always in the
  normal map already, and a Painter export has a height map for every set, so it turned Poiyomi's parallax on for
  materials nobody wanted it on; to be researched before it comes back). A file named like one (`_Height`,
  `_HeightMap`, `_Displacement`, `_Disp`, `_Bump`) is not read and gets no warning; Painter's height channel is not exported
  on its own (its `Normal_OpenGL` holds it); no shader gets a height map or parallax, in Unity or Resonite.
  `TextureRole::Height` stays only to recognize them; `textures::drop_height_maps` and `AvatarConfig::from_json`
  take them out of older projects when they load
- assignment (`avipack_core::textures::assign`, task 012), pure Rust on the derived data, last step of derive:
    - raw Painter channels (`Channel_userN`, no role): role from the channel's user label (`Outline Mask`, `Glow`, read like a file-name suffix), else from the file name of a project-preset output map that holds only that channel (`L`, `RGB`, `RGBA`; a channel packed with others into one file says nothing). Only opacity, metallic, roughness, smoothness, emission, occlusion, outline mask and shadow ramp mask (one that names height is dropped, see height maps); an unknown mask stays unknown (`warn-texture-channel-unknown`), a role the set already has is not used (`warn-texture-channel-duplicate`, info). Not from the Unity project yet
    - per material of the model, in this order: the user's override (config, confidence 1); the Unity project's material (the model's material remap, else the renderer slot of the mesh holding it, else a project material of the same name): its texture properties (`_MainTex`, `_BumpMap`, `_EmissionMap`, `_OcclusionMap`, `_MetallicGlossMap`, `_AlphaMask`, `_OutlineMask`, `_ShadowRampMask`) are found among the inputs by file stem (case ignored), confidence 1, the set holding the base colour (else most of them) fills the roles the Unity material leaves empty; else texture set names
    - name match, against the material name, the Unity material's name (x0.9) and the name of a mesh whose only material it is (x0.8): same name 1, same apart from case 0.95, same key 0.85 (words split at separators, camelCase and letter/digit changes, lowercased, `M_` `Mat_` `T_` `Tex_` prefixes and `_mat` `_mtl` `_tex` `_texture(s)` `_set` suffixes dropped), same key apart from trailing numbers 0.7 (`Body.001` / `Body`; also `Outfit_1` / `Outfit_2`, so an exact number wins), one key a run of the other's words 0.6 (`Avatar_Body` / `Body`, the shorter at least 3 letters); below 0.45 no match. Ties: the set with more maps, then input order, confidence x0.75 and `warn-assign-ambiguous` (info). One set may feed several materials
    - loose files with a role (name without the role suffix, else the folder name) fill roles still empty, for the material(s) they match best
    - word matching (task 046, `name_words`, `word_score`), the fallback for a material that still has no textures and no override of the user: names are split into words like the name key (spaces, `_ - . ( ) [ ]` and anything else not a letter or digit, camelCase and letter/digit changes, lowercased), the image extension dropped, then words naming a texture slot (every file-name suffix of ingest plus `base` `ambient` `map` `gl` `dx` `main` `shadow` `ramp` ...; the slot comes from the suffix, not from here), the `mat` / `tex` / `set` words, numbers, single ASCII letters and repeats dropped: `Baggy_jeans_-_Black_-_Dragon.png` -> `baggy jeans black dragon`
        - a word counts 1 when the same, 0.6 when one starts with the other and the shorter has 3+ letters (`jean` / `jeans`); score = 0.75 x share of the material's words found + 0.25 x share of the candidate's words found (`Jeans` / that file 0.81, `baggy_jeans_mat` 0.875), times the alias factor (Unity name x0.9, mesh name x0.8); below 0.4 no match
        - candidates: texture sets and loose files (a file without a role is taken as the base colour) that no other match uses, so a word match never takes textures from a name or Unity match or from a file the user gave another material (right-click, source dropdown); a material set to Chosen with "As found" keeps its word match; one candidate may feed several word-matched materials. Ties: more maps, then input order (sets first), confidence x0.75 and `warn-assign-ambiguous`
        - `matchedBy: wordMatch`, confidence 0.2 + 0.2 x score (always below every name match), a `warn-assign-word-match` info note; the UI shows it as "only some words match, check this" (warning tone) with its own hint
    - only maps with content are used, the first of each role in a set
    - warnings (`locales/en/assign.ftl`): a material without textures `warn-assign-material-no-textures` (info when no texture was given at all); a set nothing uses `warn-assign-set-unused`; a map of a used set or a loose file nothing uses `warn-assign-map-unused` (info) / `warn-assign-file-unused`, unless ingest or Painter already warned about that file; overrides naming a material, set or file that is gone `warn-assign-override-unknown-*`
    - `derived.json` keeps the automatic result (no overrides); the UI and the generation call `assign::apply(derived, &config.textures)`, which replaces `assignments` and every `warn-assign-*` warning
## texture repacking
Code: `avipack_core::textures::repack` (`plan`, `run`; pixel rules in `repack/pixels.rs`), task 013. Pure Rust on
`image`, run off the UI thread by the caller, cancellable between files (`cancel` flag), files made in parallel.
- input: the assignment with the user's overrides (`assign::assign(derived, &config.textures)`, run by `plan`),
  i.e. per material role -> image path of loose files and Painter export maps (raw `userN` channels with the role
  the assignment step gave them). Inputs are only read
- per material and target shader: Unity gets Poiyomi Toon (Quest variants reuse its files for VRChat's Toon
  Standard, unity_formats.md, Quest materials: no extra files), Resonite the material's shader (`resonite.materialShaders`,
  else `resonite.shader`). A platform that is not a target (`config.targets`) gets no slots and no files
- output: PNG files in `<project cache>/textures/` (`repack::cache_dir`), emptied at the start of each run, named
  `<material>_<layout>.png` (file-system safe, unique; these are the names `unityMaxSizePerTexture` keys on).
  The same layout from the same source maps is one file, shared by every material and shader using it (Poiyomi's
  `_MainTex` and Xiexe's `MainTexture` are one file). The result lists every file (size, channels, bit depth,
  alpha use) and per material / shader the slots and their file; 017 / 018 / 023 read it
- slots and layouts (Poiyomi Toon 10.0.31 property names, checked in its `Poiyomi Toon.shader`; Resonite fields from
  mapping.md):

  | Slot | Poiyomi Toon | XiexeToon | PBS Metallic | PBS Specular | Layout |
  | --- | --- | --- | --- | --- | --- |
  | base colour | `_MainTex` | `MainTexture` | `AlbedoTexture` | `AlbedoTexture` | RGB base colour (sRGB), A opacity: the opacity map, else the base colour's alpha when used, else no alpha channel. PBS Specular with a metallic map: base colour x (1 - metallic) in linear space (`BaseColorSpecular`) |
  | normal | `_BumpMap` | `NormalMap` | `NormalMap` | `NormalMap` | RGB, OpenGL (Y+); DirectX maps get G = 1 - G |
  | metallic | `_MochieMetallicMaps` | `MetallicGlossMap` | `MetallicMap` | `SpecularMap` | Poiyomi: R metallic, G smoothness, B reflection mask 1, A specular mask 1 (the shader's packer order, default channels R / G); Xiexe and PBS Metallic: R metallic, G 0, B 0, A smoothness; PBS Specular: RGB specular colour (sRGB) = lerp(0.04, base colour, metallic) in linear space (Unity's dielectric value), A smoothness |
  | emission | `_EmissionMap` | `EmissionMap` | `EmissiveMap` | `EmissiveMap` | RGB (sRGB) |
  | occlusion | `_LightingAOMaps` (R) | `OcclusionMap` | `OcclusionMap` | `OcclusionMap` | gray |
  | outline mask | `_OutlineMask` (R) | `OutlineMask` | - | - | gray |
  | shadow ramp mask | - | `ShadowRampMask` | - | - | gray |

  A map the shader has no slot for is not used there (`warn-repack-no-slot`, info). Poiyomi's alpha is in
  `_MainTex`, so its `_AlphaMask` is not used; its Reflections & Specular, emission and outline sections
  are turned on by the material writer (018) when the slot is filled
- metallic: the metallic map, else R of a metallic/smoothness map, else 0. Smoothness: the smoothness map, else
  1 - roughness (Painter's roughness is perceptual, as Unity's smoothness is 1 - perceptual roughness), else A of a
  metallic/smoothness map (1 when it has no alpha), else 0.5 (info `warn-repack-smoothness-default`, once per
  material)
- channels: a single-value role (metallic, roughness, masks, AO, opacity) reads the first channel (gray, or R
  of an RGB file). Colour channels (base colour, emission) of a linear source (EXR) are encoded to sRGB; data
  channels are never converted. EXR values are clamped to 0-1; ingest already warns (`warn-texture-values-clipped`)
- bit depth: the deepest source of the file, at most 16 (EXR / float -> 16), at least 8; 8-bit sources stay 8-bit
  and come out bit-exact. Constant channels (Poiyomi's B / A, a default smoothness) don't count
- size: the largest source of the file, scaled down to the file's max size; a file made only of single-colour maps
  is written at 4 x 4 (`size::FLAT_SIZE`, task 104: the colour, at almost no memory; the size table shows the source
  size read and 4 x 4 written) (task 080, doc/config.md, textures: the
  longer side at most that, aspect kept, never enlarged; `textures::size::fit`) for every target; a smaller source
  packed with it is scaled up to that size (bilinear, info `warn-repack-resized`, only when a source is really
  enlarged). Unity also imports the file at its max size (017)
- a source that can't be read is left out of its file (`warn-repack-unreadable`); a file with no readable source is
  not written and its slots stay empty. A file that can't be written stops the run (`RepackError::Write`)
- Resonite normal maps: OpenGL (Y+, green up) like Unity. Resonite renders with Unity's shaders (Xiexe is a Unity
  shader, PBS the Unity Standard shader) and its reference package marks the normal map only with `IsNormalMap`
  (doc/resonite_package.md); not yet checked in Resonite (023 / 029). Its data maps (metallic, occlusion, masks)
  should be linear (`StaticTexture2D` colour profile, 023)
- tests (`textures/repack/tests.rs`): per layout known input pixels -> expected output pixels (Poiyomi, XiexeToon,
  PBS Metallic, PBS Specular), DirectX normals, roughness, 16-bit and EXR, scaling, overrides, targets, cancel
## performance rank
Code: `avipack_core::performance` (`estimate`, `unity_meshes`), task 020. Pure Rust on the derived data, the config
and the texture repacking plan (`repack::plan`), recomputed when shown, never stored. VRChat PC, and mobile for a
Quest variant (task 032, below).
- limits: VRChat's "Performance Ranks" page, creators.vrchat.com/avatars/avatar-performance-ranking-system ("Last
  updated on Oct 21, 2026", read 2026-11-29), PC table, shipped in `Stat::limits`. A value above a rank's limit
  moves to the next rank, above Poor is Very Poor; the overall rank is the worst stat's, and the stats with that rank
  are the ones that "set" it (none when Excellent). When VRChat changes the table, update `Stat::limits` and the
  date here
- what counts: every object of the Unity prefab, **disabled ones included** (the page: all GameObjects and
  components, also disabled ones, count). So the base avatar counts every mesh copy (they are in the base prefab,
  off), a variant only the copies it keeps. Removals of the variant and of left-out toggles (`removed_for`) are gone
- stats: triangles (the export's count per mesh / copy from `derived.decimation` when its ratio is the config's,
  else triangles x ratio: an estimate), skinned meshes (every mesh when there is an armature; without one, the
  meshes with shape keys), basic meshes (the rest), material slots (non-empty slots, the FBX keeps no empty ones),
  PhysBone components (chains on a bone of the model), PhysBone transforms (root and everything below it, ignored
  bones and their children left out), PhysBone colliders (config colliders on a bone of the model; 019 writes one
  component each), collision checks (per chain: (transforms - 1) x its colliders; the root does not move),
  animators (1: the model's root Animator; VRCFury adds none), bones (every bone of the armature, as Unity's skinned
  renderers list them), texture memory. Everything else in VRChat's table (lights, particles, cloth, contacts,
  constraints, audio, raycasts, ...) is 0 in the app's output. Bounds are not estimated (they never block an avatar)
- texture memory: the files of the Poiyomi slots of the materials on the prefab's renderers (a slot a left-out toggle
  swaps at start counts the swapped material), each file once, as Unity imports it (`.meta`, 017): the size it is
  written at (the largest source map's, scaled down to the file's max size), each side to the nearest power of two
  (`nPOTScale` ToNearest), scaled to the max size, full mip chain; by the file's format (task 080): compressed is
  DXT5 (16 bytes per 4 x 4 block) for normal maps and base colour with alpha used, DXT1 (8 bytes) for the rest (an
  alpha that is 1 everywhere, as in Poiyomi's packed map, is dropped), high quality BC7 (16 bytes a block),
  uncompressed 4 bytes a pixel (RGBA 32 bit; an estimate, not checked against the SDK). Plus `POIYOMI_DEFAULT_TEXTURE_BYTES`
  (5 046 864 bytes, ~4.8 MB): Poiyomi Toon 10.0.31's default textures (text glyphs 1024 x 1024 RGBA32, LUTs, ramps,
  distortion maps), on every Poiyomi material and counted once; measured, so re-measure with a new Poiyomi version
- marked as estimates (`≈` in the UI): texture memory, PhysBone transforms and collision checks (rules that matched
  the SDK on the reference avatar, not the SDK's code), bones, and triangles while a decimation was not exported yet
- checked against the SDK (test `tests/performance_reference.rs`, fixture
  `tests/fixtures/unity2022-reference/performance.json` from `test/unity2022/performance_check.py`, VRChat SDK
  3.10.6, Unity 2022.3.22): the reference avatar's base prefab and variant give the SDK's value and rating for every
  stat and the SDK's overall rank (base Medium, set by its 3 skinned meshes; the variant without Glasses Good, set
  by 2), texture memory within 0.01 MB (the SDK's Profiler sizes add a few hundred
  bytes per texture). Found there: disabled meshes count (Hat is off), all 26 bones are in every renderer, the Tail
  chain (Tail, Tail.001; Tail.002 ignored) is 2 transforms with 2 colliders and 2 collision checks
- **Quest variants** (task 032): the same stats, ranked against the page's "Mobile Limits" (`Stat::mobile_limits`,
  same page and date; `Estimate::mobile`). The UI labels it "Rank (Quest)". Texture memory: the files of the slots
  the Quest materials take over (base colour, normal, metallic, emission, occlusion; unity_formats.md, Quest
  materials), each once, as Android imports them: the size the file is written at, the Android max size
  (`questMaxSize`, never above the file's max size),
  ASTC 6x6 (16 bytes per 6 x 6 block, alpha or not), full mip chain; no Poiyomi default textures (Toon Standard's
  shadow ramp, 256 x 32, is not counted). Above Poor on a PhysBone stat VRChat removes every PhysBone on mobile
  (`Stat::mobile_hard_limit`). Not checked against the SDK's mobile numbers yet (`performance_check.py` runs the PC
  stats)

## avatar setup
- unity: the avatar descriptor is set up automatically, nothing for the user to configure:
    - visemes from shape key names (config.md, default rules), lip sync and eyelids on the face mesh
    - eye look from the eye bones of the humanoid mapping (none when the rig doesn't map)
    - view position from the head / eye position (`avipack_core::rules::avatar_setup`, recomputed, not stored):
      between the eye bones' heads, 3 cm x scale forward (-Y in Blender); without eyes the head bone's head 8 cm
      x scale up and forward (info); scale = head bone height / 1.5 m. No head: none (warning; the descriptor
      then keeps the SDK's default (0, 1.6, 0.2)). Starting values; the prefab writer (019) puts them into the
      descriptor; on the test avatar the view position sat right in the 019 upload check
    - written by `unity::prefab` (task 019, doc/unity_formats.md, the writer): the Base prefab with the descriptor,
      PhysBones, colliders and one VRCFury component per toggle / slider, and the variant prefabs
    - humanoid rig from the bone names; a non-standard rig gets a notice in the UI, the app does not try to fix it
- resonite: the package is a ready-to-wear avatar (decided 2026-11-30; it was "the user does the avatar setup in
  Resonite" before). Besides meshes, materials, toggles, sliders and dynamic bones (023) it gets what Resonite's
  Avatar Creator adds: avatar root, rig and VRIK, proxies, voice, visemes, eyes, colliders, hands, protection
  (tasks 038-040). What each part needs and what the app derives it from: doc/resonite_avatar.md. Derived from the
  same data as Unity's descriptor: the humanoid mapping (rig, VRIK, hands, eyes), the config's visemes and eyelids
  (lip sync, blinking), the view position (head proxy)
# we derive information from blender:
- meshnames, their material slots, index, name
    - this can be used for telling which texture belongs where, atleast for guessing