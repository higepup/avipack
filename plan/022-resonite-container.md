# 022 resonitepackage container and MeshX
status: in progress
depends: 006, 021

## goal
Write a `.resonitepackage` with a mesh and textures that Resonite imports.

## scope
- in: ZIP layout, BRSON record, MeshX encoding (positions, normals, UVs, skinning, blendshapes), texture assets, asset URLs; decide shipped templates vs. pure code (the faster one wins if there is a real difference)
- out: components beyond the mesh (023)

## done when
- a generated package with one skinned mesh loads in Resonite with correct blendshapes and bones

## spec
- doc/app_control.md: Resonite row
- doc/mapping.md: mesh
