# 006 blender export: normalise, modifiers, FBX
status: done
depends: 005

## goal
Write the output FBX for Unity (and the mesh data Resonite needs) from any input.

## scope
- in: normalising (apply transforms, metres, fixed axes, armature at origin), applying modifiers while keeping shape keys (same names and order), excluded meshes, FBX export settings for Unity, re-import check of the result
- out: decimation (007), UV discard (008)

## done when
- a test mesh with a Mirror modifier and shape keys exports with the modifier applied and all keys intact
- the re-import check reports the same meshes, keys, UVs, materials and bones as derived

## spec
- doc/generation.md
- references/blender/export.py
