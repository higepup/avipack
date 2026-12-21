# 005 blender derive
status: done
depends: 003, 004

## goal
Read any model input (.blend, FBX, glTF, GLB) through headless Blender and fill the derived data.

## scope
- in: import of FBX/glTF/GLB on an empty scene, automatic object selection (main armature, all meshes deformed by or parented to it, hidden ones included, helpers ignored), meshes, material slots, shape keys + sections, keys that move vertices, UV layers, bones + parents, materials (double-sided, render method), triangle counts, hash skip for unchanged inputs, warning if the .blend is open in Blender
- out: export (006)

## done when
- tests with small generated files for each input type (including glTF quirks: unnamed UV layers, split vertices, `Icosphere` helper)
- a .blend is never saved (hash before/after)

## spec
- doc/generation/model_file.md: blender -> model file
- doc/app_control.md: Blender and FBX/glTF rows
- references/blender/derive.py
