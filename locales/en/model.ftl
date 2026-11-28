# Model warnings (avipack_core::model, scripts/blender/derive.py).

warn-blender-file-open = { $file } seems to be open in Blender. Changes that are not saved there are not read: save the file and read the inputs again.
warn-blender-several-scenes = The file has { $count } scenes; only the scene { $scene } is read.
warn-blender-several-armatures = The model has { $count } armatures; { $armature } is used, and only the meshes it moves or holds are exported.
warn-blender-no-armature = The model has no armature: every mesh is exported, without bones.
warn-blender-no-meshes = No mesh to export was found in the model.
warn-blender-mesh-no-material = The mesh { $mesh } has no material.
warn-blender-fbx-material-settings = FBX files don't say whether a material is double-sided or transparent: every material is taken as single-sided and opaque. Change this in the material settings if needed.
warn-blender-gltf-uv-names = glTF files don't keep UV map names, so UV maps are matched by their order.
