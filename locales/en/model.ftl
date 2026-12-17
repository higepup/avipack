# Model warnings (avipack_core::model, scripts/blender/derive.py).

warn-blender-file-open = { $file } seems to be open in Blender. Changes that are not saved there are not read: save the file and read the inputs again.
warn-blender-several-scenes = The file has { $count } scenes; only the scene { $scene } is read.
warn-blender-several-armatures = The model has { $count } armatures; { $armature } is used, and only the meshes it moves or holds are exported.
warn-blender-no-armature = The model has no armature: every mesh is exported, without bones.
warn-blender-no-meshes = No mesh to export was found in the model.
warn-blender-mesh-no-material = The mesh { $mesh } has no material.
warn-blender-fbx-material-settings = FBX files don't say whether a material is double-sided or transparent: every material is taken as single-sided and opaque. Change this in the material settings if needed.
warn-blender-gltf-uv-names = glTF files don't keep UV map names, so UV maps are matched by their order.
warn-blender-armature-not-read = The mesh { $mesh } is moved by the armature { $armature }, whose collection is not read: the mesh is read as if it had no armature.

# Export warnings (avipack_core::model::export, scripts/blender/export.py). $target is "unity" or "resonite".
warn-export-mesh-not-found = The mesh { $mesh } is no longer in the model: read the inputs again.
warn-export-modifier-topology = The modifiers of { $mesh } ({ $modifiers }) change the mesh differently for the shape key { $key }, so they can't be applied with the shape keys kept. They are left out of the export.
warn-export-modifier-disabled = The modifier { $modifier } of { $mesh } is turned off in the viewport and is left out of the export.
warn-export-bone-parent = { $mesh } is attached to the bone { $bone }; it is exported skinned to that bone, so it moves with it.
warn-export-bake-absolute = { $mesh } has absolute shape keys (Relative is off), so { $key } can't be baked; it stays a shape key.
warn-export-meshes = The exported { $target } file has the meshes { $found } instead of { $expected }.
warn-export-shape-keys = In the exported { $target } file, the shape keys of { $mesh } are { $found } instead of { $expected }.
warn-export-uv-layers = In the exported { $target } file, the UV maps of { $mesh } are { $found } instead of { $expected }.
warn-export-materials = In the exported { $target } file, the materials of { $mesh } are { $found } instead of { $expected }.
warn-export-geometry = In the exported { $target } file, { $mesh } has { $found } instead of { $expected }.
warn-export-bones = The exported { $target } file has the bones { $found } instead of { $expected }.
warn-export-decimation-ratio = The decimation of { $mesh } ({ $ratio }) is not a share of triangles between 0 and 1, so it is not decimated.
warn-export-decimation-mesh = { $mesh } has a decimation set but is not exported, so the setting is not used.
warn-export-clone-source = The clone { $clone } is not made: its mesh { $source } is not exported.
warn-export-clone-name = The clone { $clone } of { $source } is not made: its name is empty, has spaces at the ends, or is already used by a mesh or another clone.
warn-export-transforms = The exported { $target } file still has object transforms; the model was not fully normalised.
warn-export-turned-around = The model faced backwards (its left side was on the right), so it is turned around to face forward in the exported files. Your file is not changed.
warn-export-uv-discard = In the exported { $target } file, the UV discard tiles of { $mesh } are { $found } instead of { $expected } (tile (row, column): faces).

# UV discard layer (avipack_core::model::uv_discard, scripts/blender/avipack_uv_discard.py): Poiyomi UV tile discard, Unity only.
warn-uv-discard-tile = Turning on { $key } hides { $faces } faces of { $mesh } through UV tile discard (tile row { $row }, column { $column }).
warn-uv-discard-empty = The shape key { $key } of { $mesh } doesn't move any face completely, so UV tile discard hides nothing for it.
warn-uv-discard-overlap = { $faces } faces of { $mesh } are moved by each of { $keys }; a face can only be in one tile, so they are hidden with { $key }, the smallest part.
warn-uv-discard-partial = { $faces } faces of { $mesh } are only partly moved by { $key }; they stay visible when it's hidden through UV tile discard.
warn-uv-discard-too-many = { $mesh } has { $count } shape keys hidden through UV tile discard, but there are only { $max } tiles: { $keys } are not hidden this way.
warn-uv-discard-key-missing = The shape key { $key } set to hide faces through UV tile discard is not on { $mesh }, or { $mesh } is not exported.
warn-uv-discard-uv-channel = { $mesh } has too many UV maps: the UV discard layer would be UV channel { $channel }, but Poiyomi only reads UV0 to UV3. Remove a UV map in Blender.
warn-uv-discard-no-uv = { $mesh } has no UV map: the UV discard layer becomes its first UV map, which its textures also use, so they show single colours or flicker. Unwrap the mesh in Blender.

# Additional models (avipack_core::model::additional, task 043): $model is the file's name.
warn-additional-renamed = { $kind ->
        [mesh] The mesh
        [material] The material
       *[bone] The bone
    } { $from } of { $model } is called { $to } here: its name was already taken.
warn-additional-bones-added = { $model } adds { $count } bones the main armature doesn't have: { $bones }.
warn-additional-bones-offset = { $count } bones of { $model } sit more than 1 cm away from the main armature's bones they were matched to ({ $bones }): it may have been made for another body and not line up.
warn-additional-bones-humanoid = { $count } bones of { $model } are named differently from the main armature's and were matched through the humanoid rig: { $bones }.
warn-additional-bones-unmatched = { $count } bones of { $model } look like humanoid bones but match no bone of the main armature, so they are added as new bones and only move with the bones above them: { $bones }.
warn-additional-bones-placed = { $count } bones of { $model } match no bone of the main armature by name or humanoid rig, but sit where a bone of it does, so they were matched to that bone: { $bones }.
warn-additional-no-armature = { $model } has no armature, so it can't follow the main armature by bone names: it is attached to the bone { $bone } instead.
warn-additional-bone-unknown = The bone { $bone } chosen for { $model } is not in the main armature; it is attached to { $used } instead.
warn-additional-main-no-armature = The main model has no armature, so { $model } is added without bones.
warn-additional-unreadable = The additional model { $file } could not be read: { $detail }
warn-collections-gone = { $file } no longer has the collections { $names }: what was picked for them is forgotten.
warn-read-too = { $file } was read too: it had no earlier result to keep (not read before, its cache was cleared, or read by an earlier app version).
warn-read-renamed = { $model }: the { $kind ->
        [mesh] mesh
        [material] material
       *[bone] bone
    } { $from } is now called { $to }. Reading the files again changed how it merges with the main model (a name it clashed with is gone, or a new one clashes).
warn-read-bones-now-added = Bones of { $model } that were the main armature's own bones are now added as bones of their own: { $bones }. The main model changed, so they no longer match a bone of it; check that the piece still follows the body.
warn-read-bones-now-matched = Bones of { $model } that were added before are now the main armature's own bones: { $bones }.
warn-read-settings-moved = The settings for the { $kind ->
        [mesh] mesh
        [material] material
       *[bone] bone
    } { $from } moved to its new name { $to }.
warn-read-settings-orphaned = Settings name { $kind ->
        [mesh] meshes
        [material] materials
       *[bone] bones
    } that this read took away: { $names }. They show as no longer in the model; remove them or set them up again.
warn-read-settings-taken = { $model }'s { $kind ->
        [mesh] mesh
        [material] material
       *[bone] bone
    } is now called { $to }, a name settings were already stored under: those settings now apply to it. Check them; the settings for its old name { $from } were not moved.
