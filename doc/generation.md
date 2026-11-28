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
    - bone heads: rest pose, world space (the armature's object transform applied), Blender axes
    - materials: double-sided = no backface culling; render method from `surface_render_method`. FBX stores neither, so FBX materials are single-sided with an unknown method and a notice; glTF's `doubleSided` / `alphaMode` come through the importer
    - Blender 5.1's FBX importer fails on any FBX with a light (it sets `light.cycles.cast_shadow`, which Cycles no longer has); the derive script registers that property as a dummy before importing
    - unchanged model (same hash in `inputs.json` and a model in the previous `derived.json`): Blender is not run, the earlier model data and `warn-blender-*` warnings are kept. Texture inputs and the Unity project are read again every time (no tool needed). `.spp` inputs get a notice until task 010
- modifiers are applied **with shape keys kept** (blender's FBX exporter can't do both): a script applies each modifier on a copy per shape key and writes the keys back (same names and order); armature modifiers stay as skinning
- the model is normalised before export: transforms applied (location/rotation/scale), metres, one fixed FBX axis setting for Unity (Y up) and the same for Resonite, armature at the origin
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