# Model warnings (avipack_core::model, scripts/blender/derive.py).

warn-blender-file-open = { $file } seems to be open in Blender. Changes that are not saved there are not read: save the file and read the inputs again.
warn-blender-several-scenes = The file has { $count } scenes; only the scene { $scene } is read.
warn-blender-several-armatures = The model has { $count } armatures; { $armature } is used, and only the meshes it moves or holds are exported.
warn-blender-no-armature = The model has no armature: every mesh is exported, without bones.
warn-blender-no-meshes = No mesh to export was found in the model.
warn-blender-mesh-no-material = The mesh { $mesh } has no material.
warn-blender-fbx-material-settings = FBX files don't say whether a material is double-sided or transparent: every material is taken as single-sided and opaque. Change this in the material settings if needed.
warn-blender-gltf-uv-names = glTF files don't keep UV map names, so UV maps are matched by their order.

# Export warnings (avipack_core::model::export, scripts/blender/export.py). $target is "unity" or "resonite".
warn-export-mesh-not-found = The mesh { $mesh } is no longer in the model: read the inputs again.
warn-export-modifier-topology = The modifiers of { $mesh } ({ $modifiers }) change the mesh differently for the shape key { $key }, so they can't be applied with the shape keys kept. They are left out of the export.
warn-export-modifier-disabled = The modifier { $modifier } of { $mesh } is turned off in the viewport and is left out of the export.
warn-export-bone-parent = { $mesh } is attached to the bone { $bone }; it is exported skinned to that bone, so it moves with it.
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
