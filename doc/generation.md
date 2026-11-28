# generation process
## blender -> model file
- every model input (.blend, FBX, glTF, GLB) goes through headless blender, which writes the output FBX
- what gets exported is picked automatically; the user can exclude meshes in the UI:
    - the main armature (if there are several: the one deforming the most vertices / with a humanoid bone set)
    - every mesh deformed by it or parented to it, **including hidden ones** (hidden outfit parts are toggles)
    - not exported: meshes unrelated to the main armature, widget / bone-shape objects (e.g. glTF's `Icosphere` in `glTF_not_exported`), cameras, lights, empties without children
    - derive (`avipack_core::model`, `scripts/blender/derive.py`, task 005): only the active scene's objects are read (a notice when the blend has several scenes). "Deformed by" = an armature modifier pointing at it, or the legacy armature parent type; "parented to" = the armature anywhere up the parent chain (also bone parents). Main armature: most vertices deformed, then most humanoid-looking bone names, then the first. No armature at all: every mesh is exported (warning). Helpers: objects in a `glTF_not_exported` collection and bone custom shapes. Every object not exported is listed in `skippedObjects` with its reason; empties are listed as not exportable even with children (their transforms are applied at export, 006)
    - vertex and triangle counts are of the mesh without its modifiers (the export, 006, reports the counts after them); triangles from Blender's loop triangulation
    - shape keys: a key whose name starts with three or more `-` or `=` is a section separator; the section is its name without the dashes (none when nothing is left). "Moves vertices" compares against the reference (basis) key with a tolerance of 1e-6
    - bone heads: rest pose, world space (the armature's object transform and the scene's unit scale applied, so metres), Blender axes
    - materials: double-sided = no backface culling; render method from `surface_render_method`. FBX stores neither, so FBX materials are single-sided with an unknown method and a notice; glTF's `doubleSided` / `alphaMode` come through the importer
    - Blender 5.1's FBX importer fails on any FBX with a light (it sets `light.cycles.cast_shadow`, which Cycles no longer has); the derive script registers that property as a dummy before importing
    - unchanged model (same hash in `inputs.json` and a model in the previous `derived.json`): Blender is not run, the earlier model data and `warn-blender-*` warnings are kept. Texture inputs and the Unity project are read again every time (no tool needed). An unchanged `.spp` (same hash) whose earlier export is still complete in the cache keeps its texture sets and warnings, so Painter is not started for it
- modifiers are applied **with shape keys kept** (blender's FBX exporter can't do both): a script applies each modifier on a copy per shape key and writes the keys back (same names and order); armature modifiers stay as skinning
- the model is normalised before export: transforms applied (location/rotation/scale), metres, one fixed FBX axis setting for Unity (Y up) and the same for Resonite, armature at the origin
- export (`avipack_core::model::export`, `scripts/blender/export.py`, task 006), all in memory on the loaded input, never saved:
    - exported: derive's armature and meshes (`derived.json`) minus `excludedMeshes`; nothing is picked again. Hidden meshes are made visible (they are exported, the prefab / package hides them)
    - modifiers first, in each object's own space (a Mirror mirrors at the object's origin): every modifier enabled **in the viewport** is applied, in stack order (an armature modifier's position in the stack is ignored); disabled ones are dropped (info `warn-export-modifier-disabled`), so are armature modifiers of other armatures. Each shape key is evaluated through the modifiers with Blender's shape-key pin (the key's own shape, at full strength) and written back with its name, order, relative key, range, value, mute and vertex group. A modifier that gives a different vertex count for some key (Weld, Decimate...) can't keep the keys: it is left out with an error `warn-export-modifier-topology`
    - normalise: rest pose; every object's world transform (parents, empties in between, bone parents, constraints, the scene's unit scale) is baked into its mesh / armature data, so every object has an identity transform and the units are metres. Meshes become children of the armature (object parent). A mesh held by a bone (bone parent, also through empties) is skinned to that bone with full weight instead (info `warn-export-bone-parent`), so it follows the bone in Unity and Resonite; a mesh parented to the armature object without skinning stays a plain child. Negative scale flips the normals back. Object animation and constraints are dropped. Linked duplicates get their own mesh copy, named after the object
    - decimation (007) and the UV discard layer (008) run after normalising, on the prepared meshes (`decimate`, `uv_discard` in the script), decimation first
    - UV discard layer (`avipack_core::model::uv_discard`, `scripts/blender/avipack_uv_discard.py`, task 008), Unity FBX only (Resonite has no tile discard, mapping.md):
        - which keys: every shape key toggle with `uvDiscard` (`shapeKeys` first, in order, then the shape key actions of `toggles`), each once per mesh; a key not on the mesh, a separator or a key that moves nothing gets a warning and no tile. Clones of a mesh get the same tiles
        - tiles: worked out in Rust (`plan`), recomputed from `derived.json` + `avatar.json` whenever needed and never stored (it can't go stale when a toggle changes); task 018 calls `plan` for the Poiyomi tile discard settings. Key `i` of a mesh gets tile `i + 1` of Poiyomi's 4 x 4 grid (row `(i + 1) / 4`, column `(i + 1) % 4`); tile (0, 0) is never discarded, so at most 15 keys per mesh (the rest: warning, not hidden this way)
        - the layer `UVDiscard` is added last (a `UVDiscard` layer the source already has is reused and overwritten), so its UV channel is its index; Poiyomi reads UV0-UV3, a higher channel is an error. The active and render UV layers stay as they were
        - faces, on the final mesh in Blender: a face belongs to a key when the key moves every vertex of the face (against the reference key, tolerance 1e-5); a face moved by several keys goes to the key with the fewest faces (the first on a tie); every other face sits in tile (0, 0). Every corner gets the tile's centre
        - order: after decimation, so the faces are the final ones (assigning first would let the collapse interpolate UVs across tile borders). Decimation keeps the shape keys, so membership is just worked out again on the decimated faces; faces a collapse makes only partly moved show up in the partial count
        - statistics as warnings (`warn-uv-discard-*`, `locales/en/model.ftl`): per key the faces in its tile (info) or none (warning), faces moved by several keys and the key they went to (info), faces only partly moved (info: they stay visible)
        - the GLB is written after the layer is removed again (only when the export added it); the re-import check expects `UVDiscard` in the FBX and compares its faces per tile with the prepared scene (`warn-export-uv-discard`)
    - Unity: FBX in the project cache (`<cache>/export/<avatar>.fbx`): selected armature + meshes, `-Z` forward / `Y` up, unit scale applied with `FBX_SCALE_ALL` (Unity imports at scale 1, the `.meta` keeps file scale), no "apply transform" (`bake_space_transform` is experimental and known to break armatures, so Unity shows the usual -90° X on the root objects), every bone (PhysBones may use non-deform bones), no leaf bones, no animation, texture paths stripped, smoothing per face, quads kept
    - Resonite: GLB from the same prepared scene (`<cache>/export/<avatar>.glb`): Y up, skins, morph targets with normals and their names (`targetNames`), materials by name without images, no animation. Task 022 builds the MeshX from it (glTF is easier to read in Rust than FBX, and has the same meshes, keys and bones)
    - re-import check: each file is imported on an empty scene; the app compares with `derived.json` the meshes, shape key names and order, UV layers (names for FBX, count for glTF), material slots (empty slots left out: neither format keeps them) and bones (names, parents); and with the prepared scene the triangles, world bounds (1 mm tolerance), how many vertices each key moves (glTF: whether it moves any) and identity transforms. Differences are error warnings `warn-export-*` (`locales/en/model.ftl`)
- decimation and decimated clones happen in blender, for every input type
- config determines:
    - which meshes to decimate and how much
- must preserve blendshapes when decimating (same names and order as the source mesh)
## image gathering
- substance painter files
    - export images from it without any changes
    - determine what material slots they should be assigned to in the target platforms based on the data from blender, or substance textureset-mesh names, or guessing
- texture files
    - determine which material they should be assigned to based on name, if you cant assign it, this needs to be recorded so ui can show it
    - ingest (`avipack_core::textures::ingest`, task 011): files or folders (recursive), PNG, JPG, TGA, TIFF, EXR, PSD (own reader: flattened composite, gray/RGB, 8/16/32-bit, raw or RLE; a 4th RGB channel is read as alpha; PSB, CMYK, Lab, indexed refused)
        - role from the file-name suffix: the last 1-3 words (split at `_ - . space`), joined and lowercased, looked up in a table (`_BaseColor`, `_Base_Color`, `_Albedo`, `_D`, `_N`, `_Normal_DX`, `_MetallicSmoothness`, `_AO`, ...); trailing numbers and sizes (`1001`, `2k`) are skipped
        - files with a role are grouped into a texture set by the rest of the name, case-insensitively (the folder name when the file name is only a suffix, `Eyes/Normal.png`); a second map of a role already in the set, and files with no known role, stay loose files with a warning
        - colour space: EXR always linear; base colour, emission and unknown files sRGB; everything else linear
        - single-colour maps (alpha included) get an info warning and are not assigned; EXR values above 1 get a warning
        - in folders, hidden files, `Thumbs.db`, `desktop.ini` and Unity `.meta` files are skipped silently; any other non-image file gets an info warning (a warning when given directly)
## avatar setup
- unity: the avatar descriptor is set up automatically, nothing for the user to configure:
    - visemes from shape key names (config.md, default rules), lip sync and eyelids on the face mesh
    - eye look from the eye bones of the humanoid mapping (none when the rig doesn't map)
    - view position from the head / eye position (`avipack_core::rules::avatar_setup`, recomputed, not stored):
      between the eye bones' heads, 3 cm x scale forward (-Y in Blender); without eyes the head bone's head 8 cm
      x scale up and forward (info); scale = head bone height / 1.5 m. No head: none (warning). Starting values,
      to check in Unity (019)
    - humanoid rig from the bone names; a non-standard rig gets a notice in the UI, the app does not try to fix it
- resonite: the package holds everything except the avatar setup (meshes, materials, toggles, sliders, dynamic bones); the user does the avatar setup in Resonite
# we derive information from blender:
- meshnames, their material slots, index, name
    - this can be used for telling which texture belongs where, atleast for guessing