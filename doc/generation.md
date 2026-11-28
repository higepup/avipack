# generation process
## blender -> model file
- every model input (.blend, FBX, glTF, GLB) goes through headless blender, which writes the output FBX
- what gets exported is picked automatically; the user can exclude meshes in the UI:
    - the main armature (if there are several: the one deforming the most vertices / with a humanoid bone set)
    - every mesh deformed by it or parented to it, **including hidden ones** (hidden outfit parts are toggles)
    - not exported: meshes unrelated to the main armature, widget / bone-shape objects (e.g. glTF's `Icosphere` in `glTF_not_exported`), cameras, lights, empties without children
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
    - visemes from shape key names
    - eye look from the eye bones
    - view position from the head / eye position
    - humanoid rig from the bone names; a non-standard rig gets a notice in the UI, the app does not try to fix it
- resonite: the package holds everything except the avatar setup (meshes, materials, toggles, sliders, dynamic bones); the user does the avatar setup in Resonite
# we derive information from blender:
- meshnames, their material slots, index, name
    - this can be used for telling which texture belongs where, atleast for guessing